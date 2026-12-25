# =============================================================================
# Liquid Cards OS — Global Multi-Region Infrastructure Blueprint (Terraform)
# Active-Active Regional Cells + Managed PostgreSQL 16 (Data Residency) +
# Global Anycast QUIC HTTP/3 & TCP Load Balancer
# =============================================================================

terraform {
  required_version = ">= 1.8.0"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.70"
    }
  }
}

# -----------------------------------------------------------------------------
# Input Variables
# -----------------------------------------------------------------------------
variable "environment" {
  description = "Deployment environment name (production, staging)."
  type        = string
  default     = "production"
}

variable "regions" {
  description = "Active-active cloud regions hosting isolated Liquid Cards OS data-residency cells."
  type        = list(string)
  default     = ["eu-west-3", "us-east-1", "ap-northeast-1", "af-south-1"]
}

variable "postgres_engine_version" {
  description = "Managed PostgreSQL 16 engine version across all regional primaries."
  type        = string
  default     = "16.4"
}

variable "postgres_instance_class" {
  description = "Managed PostgreSQL instance size for regional primaries and sync replicas."
  type        = string
  default     = "db.r7g.xlarge"
}

variable "db_master_username" {
  description = "PostgreSQL cluster master username (rotated via Secrets Manager)."
  type        = string
  default     = "liquid_admin"
}

variable "gateway_min_replicas" {
  description = "Minimum liquid-gateway pods per regional cell."
  type        = number
  default     = 3
}

variable "gateway_max_replicas" {
  description = "Maximum liquid-gateway pods per regional cell (HPA ceiling)."
  type        = number
  default     = 50
}

# -----------------------------------------------------------------------------
# Regional Residency Metadata Mapping
# -----------------------------------------------------------------------------
locals {
  region_cells = {
    "eu-west-3" = {
      data_region = "eu-west-paris"
      compliance  = "GDPR"
      currency    = "EUR"
      vpc_cidr    = "10.10.0.0/16"
    }
    "us-east-1" = {
      data_region = "us-east-virginia"
      compliance  = "CCPA"
      currency    = "USD"
      vpc_cidr    = "10.20.0.0/16"
    }
    "ap-northeast-1" = {
      data_region = "ap-northeast-tokyo"
      compliance  = "APPI"
      currency    = "JPY"
      vpc_cidr    = "10.30.0.0/16"
    }
    "af-south-1" = {
      data_region = "af-west-dakar"
      compliance  = "CEDEAO-CDP"
      currency    = "XOF"
      vpc_cidr    = "10.40.0.0/16"
    }
  }

  active_cells = {
    for r in var.regions : r => lookup(local.region_cells, r, {
      data_region = r
      compliance  = "LOCAL"
      currency    = "USD"
      vpc_cidr    = "10.99.0.0/16"
    })
  }

  common_tags = {
    Project     = "liquid-cards-os"
    Environment = var.environment
    ManagedBy   = "terraform"
  }
}

# -----------------------------------------------------------------------------
# Provider Aliases (One Per Sovereign Cell Region)
# -----------------------------------------------------------------------------
provider "aws" {
  region = "eu-west-3"
}

provider "aws" {
  alias  = "eu_west_3"
  region = "eu-west-3"
}

provider "aws" {
  alias  = "us_east_1"
  region = "us-east-1"
}

provider "aws" {
  alias  = "ap_northeast_1"
  region = "ap-northeast-1"
}

provider "aws" {
  alias  = "af_south_1"
  region = "af-south-1"
}

# -----------------------------------------------------------------------------
# Primary Sovereign Cell Example: eu-west-paris (PostgreSQL 16 + KMS + Proxy)
# In production, each region in var.regions instantiates this cell module
# with its regional provider alias so PII never crosses jurisdictional borders.
# -----------------------------------------------------------------------------
resource "aws_kms_key" "cell_data_key" {
  for_each                = local.active_cells
  description             = "Liquid Cards OS KMS key for cell ${each.value.data_region} (${each.value.compliance})"
  deletion_window_in_days = 30
  enable_key_rotation     = true

  tags = merge(local.common_tags, {
    DataRegion = each.value.data_region
    Compliance = each.value.compliance
    CloudRegion = each.key
  })
}

resource "aws_db_parameter_group" "postgres16_liquid" {
  name        = "liquid-os-pg16-${var.environment}"
  family      = "postgres16"
  description = "Liquid Cards OS PostgreSQL 16 parameters (RLS, SCRAM-SHA-256, strict SSL)"

  parameter {
    name  = "rds.force_ssl"
    value = "1"
  }

  parameter {
    name  = "password_encryption"
    value = "scram-sha-256"
  }

  parameter {
    name  = "log_min_duration_statement"
    value = "250"
  }

  tags = local.common_tags
}

resource "aws_rds_cluster" "regional_postgres" {
  for_each = local.active_cells

  cluster_identifier              = "liquid-pg16-${replace(each.value.data_region, "_", "-")}-${var.environment}"
  engine                          = "aurora-postgresql"
  engine_mode                     = "provisioned"
  engine_version                  = var.postgres_engine_version
  database_name                   = "liquid_os"
  master_username                 = var.db_master_username
  manage_master_user_password     = true
  storage_encrypted               = true
  kms_key_id                      = aws_kms_key.cell_data_key[each.key].arn
  backup_retention_period         = 35
  deletion_protection             = true
  copy_tags_to_snapshot           = true
  enabled_cloudwatch_logs_exports = ["postgresql"]

  tags = merge(local.common_tags, {
    DataRegion  = each.value.data_region
    Compliance  = each.value.compliance
    CloudRegion = each.key
  })
}

resource "aws_rds_cluster_instance" "regional_postgres_nodes" {
  for_each = local.active_cells

  identifier                 = "liquid-pg16-${replace(each.value.data_region, "_", "-")}-primary"
  cluster_identifier         = aws_rds_cluster.regional_postgres[each.key].id
  instance_class             = var.postgres_instance_class
  engine                     = aws_rds_cluster.regional_postgres[each.key].engine
  engine_version             = aws_rds_cluster.regional_postgres[each.key].engine_version
  db_parameter_group_name    = aws_db_parameter_group.postgres16_liquid.name
  publicly_accessible        = false
  auto_minor_version_upgrade = true

  tags = merge(local.common_tags, {
    DataRegion  = each.value.data_region
    CloudRegion = each.key
  })
}

# -----------------------------------------------------------------------------
# Global Anycast Edge Load Balancer (QUIC HTTP/3 UDP :443 + HTTPS/WSS TCP :443)
# -----------------------------------------------------------------------------
resource "aws_globalaccelerator_accelerator" "liquid_anycast" {
  name            = "liquid-cards-os-anycast-${var.environment}"
  ip_address_type = "DUAL_STACK"
  enabled         = true

  tags = merge(local.common_tags, {
    Protocol = "QUIC-HTTP3-LCBP"
  })
}

resource "aws_globalaccelerator_listener" "quic_http3_udp" {
  accelerator_arn = aws_globalaccelerator_accelerator.liquid_anycast.id
  client_affinity = "SOURCE_IP"
  protocol        = "UDP"

  port_range {
    from_port = 443
    to_port   = 443
  }
}

resource "aws_globalaccelerator_listener" "https_ws_tcp" {
  accelerator_arn = aws_globalaccelerator_accelerator.liquid_anycast.id
  client_affinity = "NONE"
  protocol        = "TCP"

  port_range {
    from_port = 443
    to_port   = 443
  }
}

resource "aws_globalaccelerator_endpoint_group" "regional_quic_endpoints" {
  for_each = local.active_cells

  listener_arn                  = aws_globalaccelerator_listener.quic_http3_udp.id
  endpoint_group_region         = each.key
  health_check_protocol         = "HTTP"
  health_check_port             = 8080
  health_check_path             = "/api/v1/health"
  health_check_interval_seconds = 10
  threshold_count               = 2
  traffic_dial_percentage       = 100
}

resource "aws_globalaccelerator_endpoint_group" "regional_https_endpoints" {
  for_each = local.active_cells

  listener_arn                  = aws_globalaccelerator_listener.https_ws_tcp.id
  endpoint_group_region         = each.key
  health_check_protocol         = "HTTP"
  health_check_port             = 8080
  health_check_path             = "/api/v1/health"
  health_check_interval_seconds = 10
  threshold_count               = 2
  traffic_dial_percentage       = 100
}

# -----------------------------------------------------------------------------
# Outputs
# -----------------------------------------------------------------------------
output "anycast_dns_name" {
  description = "Global Anycast DNS endpoint serving QUIC/HTTP3 (UDP 443) and HTTPS/WS (TCP 443)."
  value       = aws_globalaccelerator_accelerator.liquid_anycast.dns_name
}

output "anycast_ip_sets" {
  description = "Global static Anycast IPv4/IPv6 addresses for liquid-gateway edge routing."
  value       = aws_globalaccelerator_accelerator.liquid_anycast.ip_sets
}

output "regional_cells" {
  description = "Configured data-residency cells and compliance jurisdictions."
  value       = local.active_cells
}

output "regional_postgres_endpoints" {
  description = "Regional PostgreSQL 16 primary writer endpoints (cell-pinned)."
  value = {
    for r, cluster in aws_rds_cluster.regional_postgres :
    r => cluster.endpoint
  }
}
