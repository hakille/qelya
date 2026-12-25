# Architecture Internationale de Production — Qelya v0.7.0

> **Classification** : Document d'Architecture Technique & Sécurité (Principal Infrastructure Blueprint — Rust Core, SSE & `LCBP v0.1`)  
> **Version** : `v0.7.0` (2026 — Zero-Chrome Pure Intent OS + Living Intelligence · Production Multi-Régions)  
> **Périmètre** : Topologie Edge Active-Active, SSE Streaming & Pilote LLM Multi-Fournisseurs Optionnel (Gemini / OpenAI Rustls), Connecteurs Temps Réel (CoinGecko, Franceinfo RSS, Open-Meteo, Wikipédia, BCE), PostgreSQL 16 & Souveraineté des Données, Authentification Zero-Trust, Observabilité Prometheus (`/api/v1/metrics`), Gouvernance IA (Meta Muse × Google A2UI 1.0 × MCP)

---

## 1. Topologie Multi-Régions Globale (Active-Active Edge)

**Qelya** opère une architecture **Active-Active Multi-Régions** propulsée par son moteur **Rust Core** (`liquid-gateway`, `liquid-core`) conçue pour une latence p99 inférieure à **35 ms** sur le rendu incrémental de cartes binaires (**LCBP v0.1** sur QUIC/HTTP3) tout en garantissant une **résidence stricte des données** par juridiction.

### 1.1 Carte des Cellules Régionales (Cells)

| Cellule Logique (`data_region`) | Région Cloud | Juridiction & Conformité | Devise par défaut | Rôle dans la Topologie |
| :--- | :--- | :--- | :--- | :--- |
| `eu-west-paris` | `eu-west-3` (Paris) | **RGPD (UE)** / DSP2 / ACPR | `EUR` | Cellule primaire Europe + siège réglementaire |
| `us-east-virginia` | `us-east-1` (N. Virginia) | **CCPA / CPRA** / SOC 2 Type II | `USD` | Cellule primaire Amériques |
| `ap-northeast-tokyo` | `ap-northeast-1` (Tokyo) | **APPI (Japon)** / MAS | `JPY` | Cellule primaire Asie-Pacifique |
| `af-west-dakar` | `af-south-1` / PoP Dakar | **CEDEAO / CDP Sénégal** / UEMOA | `XOF` | Cellule primaire Afrique de l'Ouest (Mobile Money & Paiements instantanés) |

### 1.2 Routage Anycast QUIC HTTP/3 & Double Pile Transport

```mermaid
flowchart TD
    Client["Client Mobile / Web / Desktop<br/>(QUIC HTTP/3 + LCBP v0.1 | Fallback WSS/HTTPS)"]
    Anycast["Global BGP Anycast Edge<br/>UDP :443 (QUIC/LCBP) & TCP :443 (HTTP/3 + WSS)"]
    GeoRouter["Cell Directory & Home-Region Router<br/>(JWT Claim `region` / Anycast Geo-Proximity)"]

    subgraph EU["Cellule eu-west-paris (RGPD)"]
        GW_EU["liquid-gateway Pods (HPA 3..50)<br/>:8080 HTTP/WS | :8443 QUIC"]
        PGB_EU["PgBouncer (Transaction Mode)"]
        PG_EU[("PostgreSQL 16 Primary + Sync Standby<br/>RLS + Partition `eu-west-paris`")]
        RD_EU[("Redis 7 Cluster<br/>Rate-Limit & Pub/Sub")]
    end

    subgraph US["Cellule us-east-virginia (CCPA)"]
        GW_US["liquid-gateway Pods (HPA 3..50)"]
        PG_US[("PostgreSQL 16 Primary + Sync Standby")]
    end

    subgraph AP["Cellule ap-northeast-tokyo (APPI)"]
        GW_AP["liquid-gateway Pods (HPA 3..50)"]
        PG_AP[("PostgreSQL 16 Primary + Sync Standby")]
    end

    subgraph AF["Cellule af-west-dakar (CEDEAO/CDP)"]
        GW_AF["liquid-gateway Pods (HPA 3..50)"]
        PG_AF[("PostgreSQL 16 Primary + Sync Standby")]
    end

    Client --> Anycast --> GeoRouter
    GeoRouter -->|"region=eu-west-paris"| GW_EU
    GeoRouter -->|"region=us-east-virginia"| GW_US
    GeoRouter -->|"region=ap-northeast-tokyo"| GW_AP
    GeoRouter -->|"region=af-west-dakar"| GW_AF

    GW_EU --> PGB_EU --> PG_EU
    GW_EU --> RD_EU
```

### 1.3 Contrats Réseau, QUIC & Objectifs de Disponibilité (SLO)

- **Transport Primaire — QUIC / HTTP3 (`UDP :443 -> :8443`)** :
  - Négociation ALPN `lcbp/0.1` et `h3` via `quinn` + `rustls` (TLS 1.3 obligatoire, 0-RTT désactivé pour toute mutation financière afin d'éliminer le risque de rejeu).
  - Affinité de connexion garantie au niveau Kubernetes (`externalTrafficPolicy: Local`) et eBPF QUIC Connection-ID routing pour éviter les réinitialisations lors des migrations réseau Wi-Fi ↔ 5G.
- **Transport de Repli — HTTPS & WebSocket Binaire (`TCP :443 -> :8080`)** :
  - `/ws/lcbp` transporte les mêmes trames binaires LCBP v0.1 chiffrées pour les environnements d'entreprise bloquant UDP.
- **Budgets SLO / Résilience** :
  - Disponibilité Edge & API : **99,99 %** (≤ 52,6 min/an).
  - Latence p95 trame LCBP (edge local) : **< 18 ms** ; exécution de paiement signée Ed25519 : **< 120 ms**.
  - **RPO = 0** intra-région (réplication synchrone PostgreSQL multi-AZ) ; **RTO < 30 s** par bascule automatique Patroni/RDS Multi-AZ.
  - **Isolation de souffle (Blast Radius)** : chaque cellule est autonome (aucune dépendance synchrone inter-régions sur le chemin critique d'authentification ou de paiement).

---

## 2. PostgreSQL 16, Souveraineté des Données & Grand Livre Double-Entrée

### 2.1 Partitionnement Régional & Résidence des Données (RGPD / CCPA / APPI / CEDEAO)

Chaque utilisateur possède une colonne immuable (sauf migration explicite auditée) `data_region` :
1. **Cell-Pinned Storage** : les données personnelles (PII, préférences AEAD, passkeys, écritures comptables, historique IA) résident **physiquement et exclusivement** dans le cluster PostgreSQL 16 de la cellule correspondante.
2. **Global Routing Index minimaliste (Zero-PII)** : un annuaire global répliqué en lecture seule ne stocke que `(hmac_sha256(email_normalized, routing_pepper) -> data_region)`. Aucune donnée personnelle en clair ne traverse les frontières juridictionnelles.
3. **Migration de Résidence (`update_region_locale`)** : lors d'un changement de région initié par l'utilisateur, un job orchestré exécute un export chiffré par clé de session éphémère, importe dans la cellule cible, valide les empreintes de grand livre, bascule le pointeur de routage et purge cryptographiquement (crypto-shredding) la cellule source après la période légale de rétention comptable.

### 2.2 Row-Level Security (RLS) — Isolation Défense en Profondeur

Toutes les tables sensibles activent `ENABLE ROW LEVEL SECURITY` et `FORCE ROW LEVEL SECURITY`. Avant toute requête applicative dans une transaction PgBouncer, la passerelle injecte le contexte de session :

```sql
SELECT
  set_config('app.current_user_id', $1, true),
  set_config('app.current_region',  $2, true),
  set_config('app.service_role',    'user', true);
```

- `is_local = true` garantit que les variables disparaissent automatiquement à la fin de la transaction — **100 % compatible avec PgBouncer en mode `transaction`**, zéro fuite de contexte entre connexions mutualisées.
- Même en cas d'oubli d'une clause `WHERE user_id = ...` dans un handler applicatif, PostgreSQL rejette ou filtre automatiquement toute ligne appartenant à un autre utilisateur ou une autre région.

### 2.3 Connection Pooling PgBouncer

- **Mode** : `pool_mode = transaction`, `default_pool_size = 40`, `max_client_conn = 5000`, `reserve_pool_size = 10`.
- **Sécurité** : authentification `scram-sha-256` + TLS 1.3 obligatoire entre `liquid-gateway`, `pgbouncer` et `postgres`.
- **Prepared Statements** : PgBouncer ≥ 1.21 (`max_prepared_statements = 200`) permettant d'exploiter les requêtes préparées `sqlx` sans casser le pooling transactionnel.

### 2.4 Grand Livre Double-Entrée & Trajectoire de Montée en Charge (PostgreSQL 16 → TigerBeetle)

Les invariants financiers ne reposent jamais uniquement sur le code applicatif :

1. **Niveau 1 (0 → 15 000 TPS par cellule) — PostgreSQL 16 natif** :
   - Tables `ledger_accounts`, `ledger_journal_entries`, `ledger_journal_lines` (`infra/migrations/0003_double_entry_ledger.sql`).
   - Un **Deferred Constraint Trigger** (`verify_journal_entry_balanced()`) vérifie au `COMMIT` que :
     - Chaque écriture possède au moins **2 lignes** ;
     - `SUM(debit_minor) = SUM(credit_minor)` avec des montants strictement positifs en unités mineures (`BIGINT`, zéro flottant) ;
     - Les écritures validées (`posted`) sont **strictement immuables** (toute correction passe par une écriture de contre-passation / reversal).
   - Clés d'idempotence (`idempotency_keys`) avec contrainte `UNIQUE (user_id, scope, key)` et hachage du payload de requête.
2. **Niveau 2 (15 000 → 1 000 000+ TPS) — Moteur Hybride TigerBeetle + Projection PostgreSQL** :
   - Les comptes chauds (ex. comptes de règlement marchand, comptes omnibus) sont basculés sur un cluster **TigerBeetle** (Viewstamped Replication, 3 nœuds NVMe par cellule, batching 8 190 transferts/trame).
   - Un flux CDC (Change Data Capture) asynchrone mais ordonné réplique les écritures confirmées dans `ledger_journal_entries` / `ledger_journal_lines` sur PostgreSQL 16 pour le reporting réglementaire, les requêtes RLS utilisateur et les audits.
   - L'abstraction Rust `LedgerStore` permet cette bascule sans changer le contrat API `/api/v1/pay/execute` ni les preuves cryptographiques `TX_CHALLENGE`.

---

## 3. Authentification & Sécurité Zero-Trust (`liquid-auth`)

### 3.1 Défense Cryptographique par Couches

| Mécanisme | Algorithme / Standard | Paramètres de Production | Menace Mitigée |
| :--- | :--- | :--- | :--- |
| **Passkeys / WebAuthn** | FIDO2 / WebAuthn L3 (COSE ES256 / EdDSA) | Défi aléatoire 32 octets (TTL 5 min), contrôle strict `sign_count > stored_sign_count` | Phishing, vol d'identifiants, clonage d'authentificateur matériel |
| **Mots de passe** | **Argon2id** (RFC 9106, PHC string) | `v=19`, `m=19456` (19 MiB min OWASP, 64 MiB prod), `t=2`, `p=1`, sel 128 bits CSPRNG | Craquage GPU/ASIC hors-ligne, tables arc-en-ciel |
| **Attestation Matérielle** | **Ed25519** (`device_keys_ed25519`) | Signature matérielle Secure Enclave / StrongBox sur chaque `TX_CHALLENGE` | Détournement de session sur paiement critique |
| **Access Tokens** | **JWT** (`HS256` / rotation `EdDSA`) | TTL strict **15 minutes** (`900 s`), claims `sub`, `email`, `region`, `sid`, `jti`, `iat`, `exp` | Réduction de la fenêtre d'exposition en cas de fuite mémoire |
| **Refresh Tokens** | Opaque 256 bits + **SHA-256** en base | Rotation systématique à chaque usage + **Détection de rejeu par famille (RFC 9700)** | Vol silencieux de jeton de rafraîchissement |
| **OAuth2 / OIDC** | Sign in with Apple / Google OIDC | PKCE `S256` obligatoire, vérification `nonce`, `aud`, `iss` et JWKS rotatifs | Interception de code d'autorisation, confusion d'identité |
| **Préférences Utilisateur** | **AEAD** (`XChaCha20-Poly1305`) | Clés dérivées HKDF par utilisateur, stockage chiffré dans `user_preferences_encrypted` | Exposition de données sensibles en cas de dump disque |

### 3.2 Rotation des Refresh Tokens & Détection de Rejeu (RFC 9700)

```mermaid
sequenceDiagram
    participant C as Client Légitime
    participant A as Attaquant (Token Volé)
    participant S as liquid-auth / PostgreSQL

    C->>S: Login (Passkey ou Argon2id)
    S-->>C: JWT_1 (15m) + RT_1 (family F1)
    Note over A: RT_1 est exfiltré
    C->>S: POST /auth/refresh (RT_1)
    S->>S: Marque RT_1 `used_at=now()`, crée RT_2 (`rotated_from=RT_1`)
    S-->>C: JWT_2 (15m) + RT_2 (family F1)
    A->>S: POST /auth/refresh (RT_1 rejoué !)
    S->>S: Détecte `RT_1.used_at IS NOT NULL` -> REUSE DETECTED !
    S->>S: Révoque TOUTE la famille F1 + session + log `token_reuse_detected`
    S-->>A: 401 AuthError::TokenReuseDetected
    C->>S: POST /auth/refresh (RT_2)
    S-->>C: 401 SessionRevoked (ré-authentification Passkey forcée)
```

- **Aucun refresh token brut** n'est jamais persisté côté serveur : seul son condensat `SHA-256` hexadécimal est stocké dans `refresh_token_families.token_hash`.
- Toute tentative de réutilisation d'un token déjà consommé ou révoqué déclenche atomiquement la révocation de toute la lignée (`family_id`) et de la session associée.

---

## 4. Gouvernance IA, Protocole MCP & Synthèse Architecturale

**Qelya** unifie trois piliers industriels de l'IA agentique sécurisée :

### 4.1 Synthèse Meta Muse × Google A2UI 1.0 × MCP

1. **Inspiration Meta Muse — Objectifs Sentinelles & Point-of-Consequence** :
   - Les agents proactifs s'exécutent en arrière-plan à partir d'objectifs déclarés dans `proactive_goals` (surveillance d'abonnements dormants, arbitrages budgétaires, alertes de voyage/transit).
   - Ils émettent des signaux structurés (`proactive_pulses`) et ne franchissent jamais une action irréversible ou financière sans une **approbation au point de conséquence** (`ai_permission_requests`) exposant explicitement : le raisonnement (`reasoning`), l'impact exact (`impact`), le niveau de risque (`risk_level`) et la réversibilité (`reversible`).
2. **Google A2UI 1.0 sur MCP — Primitives Déclaratives Natives vs Iframes HTML non fiables** :
   - Contrairement aux approches embarquant des `<iframe>` HTML/JS générés par un LLM (surface XSS, exfiltration de cookies, rupture de design system), les serveurs **MCP** (`mcp_servers`) ne retournent que des **données typées et des schémas déclaratifs A2UI 1.0 / `CardSchema`**.
   - Chaque outil MCP est soumis à un mandat explicite (`mcp_tool_grants`) précisant les scopes autorisés, un plafond d'appels horaires (`max_calls_per_hour`) et l'obligation ou non d'une confirmation au point de conséquence.
   - Les calculs d'orchestration non fiables sont confinés dans le bac à sable **Wasmtime LSM** (`liquid-wasm-sandbox`) avec budget de carburant (fuel) borné.

### 4.2 Échelle d'Autonomie IA à 4 Niveaux (`ai_autonomy_policies`)

| Niveau | Nom | Comportement Autorisé | Exigence d'Approbation | Audit & Rollback |
| :---: | :--- | :--- | :--- | :--- |
| **0** | **Observe (Lecture seule)** | Analyse du contexte, génération de cartes informatives et d'alertes `proactive_pulses`. Aucune écriture. | Aucune (aucun effet de bord) | Traces de lecture dans `proactive_pulses` |
| **1** | **Propose (Point-of-Consequence)** | Prépare une action complète dans `ai_permission_requests` avec raisonnement, impact chiffré et aperçu A2UI. | **Validation humaine obligatoire** (1-tap ou biométrie Ed25519 si financier) | Journalisé dans `ai_action_audit_log` après validation |
| **2** | **Act-with-Undo (Exécution réversible)** | Exécute automatiquement les actions réversibles à faible/moyen risque (ex. geler une carte virtuelle, catégoriser, reporter une tâche). | Notification immédiate avec bouton **Annuler (Undo)** pendant `undo_window_seconds` | `rollback_payload` obligatoire dans `ai_action_audit_log` |
| **3** | **Autonomous-within-Guardrails** | Exécution autonome dans des bornes cryptographiques strictes (`max_auto_amount_minor`, marchands autorisés, plafonds journaliers). | Biométrie exigée au-delà de `require_biometric_above_minor` | Audit immuable + kill-switch global instantané |

### 4.3 Living Intelligence v0.7.0 — Pilote LLM Optionnel, SSE Streaming & Connecteurs Temps Réel

- **Pilote LLM Multi-Fournisseurs (`crates/liquid-ai-router/src/llm.rs`)** :
  - Client TLS pur Rust (**Rustls 0.23**, `#![forbid(unsafe_code)]`, aucune dépendance native lourde) piloté par variables d'environnement optionnelles : `GEMINI_API_KEY` (Gemini `generateContent` JSON structuré) ou `OPENAI_API_KEY` (+ `OPENAI_BASE_URL` / `QELYA_LLM_MODEL`), désactivé automatiquement en `#[cfg(test)]` et lorsque `QELYA_OFFLINE=1`.
  - **Validation stricte `CardSchema`** : chaque réponse LLM est validée contre la grammaire de primitives atomiques (vérification des types, bornage des chaînes, rejet de champs non sûrs — zéro HTML/JS arbitraire). En l'absence de clé ou sur dépassement du délai (`5 s`), bascule instantanée vers le moteur local déterministe ; `GET /api/v1/health` expose `"llm_provider": "gemini" | "openai" | "local_engine"`.
- **Pipeline SSE Progressif (`POST /api/v1/stream/intent`)** :
  - Flux `text/event-stream` Axum émettant 4 étapes structurées (`understanding` 20 % → `live_data` 55 % → `composing` 85 % → `ready` 100 % avec l'`IntentResponse` complet, incluant `surface_directive` ∈ `{bank, timeline, projects, nearby, timer, markets, notes, clear}` et `surface_meta`).
- **Connecteurs Temps Réel & Stockage Notes (`liquid-mcp/src/live.rs` + `QelyaStore`)** :
  - `GET /api/v1/markets` : **CoinGecko** (`BTC`, `ETH`, `SOL`, `XAU`, timeout 3 s, cache TTL 5 min, fallback déterministe).
  - `GET /api/v1/news` : **Franceinfo RSS** (parseur XML léger sans dépendance, timeout 3 s, cache TTL 10 min, fallback éditorial FR).
  - `GET`/`POST`/`PATCH`/`DELETE /api/v1/notes` : coffre de notes intelligentes persistantes adossé à `QelyaStore` (capture instantanée via `« note : ... »`).
  - Connecteurs complémentaires : **Open-Meteo** (météo mondiale), **Wikipédia FR REST**, **Frankfurter BCE FX** (`/api/v1/fx/rates`).

---

## 5. Exploitation, Déploiement & Migrations

### 5.1 Ordre d'Exécution des Migrations PostgreSQL 16

Les scripts de `infra/migrations/` sont ordonnés lexicographiquement et montés directement dans `/docker-entrypoint-initdb.d` pour le démarrage local ainsi qu'exécutés par un job Kubernetes pre-upgrade en production :

1. `0001_core_users_regions.sql` — UUIDv7 natif PG16, `schema_migrations`, `users`, `user_preferences_encrypted`, fonctions et politiques RLS.
2. `0002_auth_passkeys_sessions.sql` — `auth_credentials` (Argon2id), `webauthn_passkeys`, `device_keys_ed25519`, `auth_sessions`, `refresh_token_families`, `oauth_identities`, `auth_audit_log` (immuable).
3. `0003_double_entry_ledger.sql` — `ledger_accounts`, `ledger_journal_entries`, `ledger_journal_lines`, trigger différé `verify_journal_entry_balanced()`, `idempotency_keys`, `tx_challenges`, `virtual_cards`, `subscriptions`.
4. `0004_ai_autonomy_permissions.sql` — `ai_autonomy_policies`, `ai_permission_requests`, `ai_action_audit_log`.
5. `0005_mcp_proactive_signals.sql` — `mcp_servers`, `mcp_tool_grants`, `proactive_goals`, `proactive_pulses`.

### 5.2 Chaîne CI/CD, Observabilité & Durcissement Conteneur (v0.7.0)

- **Pipelines GitHub Actions (`.github/workflows/`)** :
  - `ci.yml` : 3 jobs parallèles sur chaque push/PR vers `main` — `rust-core` (`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, checks `#![no_std]`), `web-os` (Node 22 + `npm ci` + `npm run build`), `android-app` (JDK 21 + Android SDK 35 + Gradle 8.8 `testDebugUnitTest assembleDebug` + `apksigner verify` + upload APK).
  - `release-android.yml` : déclenché sur tag `v*` ou `workflow_dispatch`, compile et signe `Qelya-<tag>-android.apk`, calcule l'empreinte SHA-256 et publie automatiquement l'APK et son `.sha256` sur la GitHub Release.
- **Image Multi-Étapes (`infra/Dockerfile`)** : compilation Vite/React 18 (`node:22-bookworm-slim`) → compilation Rust release (`rust:1-bookworm`) → runtime minimal (`debian:bookworm-slim`, `version="0.7.0"`, utilisateur non-root `qelya` `uid=10001`, entrypoint `tini`, `HEALTHCHECK` sur `/api/v1/health`, système de fichiers racine en lecture seule en Docker Compose & Kubernetes).
- **Stack Locale & Variables LLM (`infra/docker-compose.yml`)** : PostgreSQL 16 + Redis 7 + `ghcr.io/hakille/qelya-gateway:0.7.0` avec transfert optionnel de `GEMINI_API_KEY`, `OPENAI_API_KEY`, `OPENAI_BASE_URL` et `QELYA_LLM_MODEL`.
- **Observabilité & Autoscaling Kubernetes (`infra/k8s/deployment.yaml`, namespace `qelya`)** : image `ghcr.io/hakille/qelya-gateway:0.7.0`, références optionnelles `secretKeyRef` (`qelya-llm-secrets`, `optional: true`), annotations Prometheus (`prometheus.io/scrape: "true"`, `prometheus.io/port: "8080"`, `prometheus.io/path: "/api/v1/metrics"`), `HorizontalPodAutoscaler` de **3 à 50 réplicas** par cellule, `PodDisruptionBudget` (`minAvailable: 2`), sondes `startupProbe`, `readinessProbe` et `livenessProbe` sur `GET /api/v1/health:8080`, double exposition TCP `:8080` et UDP `:8443`.
- **Infrastructure as Code (`infra/terraform/main.tf`)** : déploiement reproductible **Qelya v0.7.0** sur `["eu-west-3", "us-east-1", "ap-northeast-1", "af-south-1"]` avec chiffrement KMS régional, PostgreSQL 16 managé (`qelya_os`) et équilibreur de charge Global Anycast QUIC/HTTP3 (`qelya-anycast`).
