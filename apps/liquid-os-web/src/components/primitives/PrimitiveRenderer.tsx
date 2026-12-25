import React from 'react';
import type { PaymentReceipt, PrimitiveNode, SingleUseVirtualCard } from '../../lib/types';
import {
  ActionChipRowView,
  AlertBannerView,
  FilteredListView,
  HeaderStatView,
  OptionSelectorView,
  ProgressSkeletonView,
  ProjectMicroActionView,
  SubscriptionGuardView,
  TimeSlotPickerView,
  TimelineStreamView,
} from './CorePrimitives';
import { CalculatorCardView, type CalculatorCard } from './CalculatorCardView';
import { DataTableView, type DataTable } from './DataTableView';
import { KnowledgeCardView, type KnowledgeCard } from './KnowledgeCardView';
import {
  PermissionGateView,
  type PermissionDecision,
  type PermissionGateCard,
} from './PermissionGateView';
import { PriceComparatorView } from './PriceComparatorView';
import { QrPayBadgeView } from './QrPayBadgeView';
import { QuizCardView, type QuizCard } from './QuizCardView';
import { SpatialMiniMapView } from './SpatialMiniMapView';
import { SplitAllocatorView } from './SplitAllocatorView';
import { VerifiedPayTriggerView } from './VerifiedPayTrigger';
import { WeatherWidgetView, type WeatherWidget } from './WeatherWidgetView';

export type RichPrimitiveNode =
  | PrimitiveNode
  | { WeatherWidget: WeatherWidget }
  | { CalculatorCard: CalculatorCard }
  | { QuizCard: QuizCard }
  | { KnowledgeCard: KnowledgeCard }
  | { DataTable: DataTable }
  | { PermissionGateCard: PermissionGateCard };

export interface PrimitiveActionHandlers {
  onExecutePayment: (params: {
    challenge_id: string;
    idempotency_key: string;
    hold_duration_ms: number;
    merchant_name: string;
    amount_minor: number;
    currency: string;
  }) => Promise<PaymentReceipt | null>;
  onControlSubscription?: (
    subId: string,
    status: 'active' | 'frozen' | 'capped',
    limitMinor?: number
  ) => Promise<void>;
  onCreateVirtualCard?: (
    merchantName: string,
    amountMinor: number,
    currency: string
  ) => Promise<void | SingleUseVirtualCard | null>;
  onVirtualCardCreated?: (card: SingleUseVirtualCard) => void;
  onShareCard?: () => Promise<{ share_id: string; share_url: string } | null>;
  onToggleProject?: (projectId: string) => Promise<void>;
  onRunIntent?: (cmd: string) => void;
  onSelectOption?: (optionId: string, priceMinor?: number | null, title?: string) => void;
  onResolvePermission?: (
    requestId: string,
    decision: PermissionDecision
  ) => Promise<void> | void;
}

interface PrimitiveRendererProps {
  node: RichPrimitiveNode;
  handlers: PrimitiveActionHandlers;
}

export const PrimitiveRenderer: React.FC<PrimitiveRendererProps> = ({ node, handlers }) => {
  if ('HeaderStat' in node) return <HeaderStatView data={node.HeaderStat} />;
  if ('SpatialMiniMap' in node) return <SpatialMiniMapView data={node.SpatialMiniMap} />;
  if ('OptionSelector' in node) {
    return (
      <OptionSelectorView data={node.OptionSelector} onSelectOption={handlers.onSelectOption} />
    );
  }
  if ('SplitAllocator' in node) {
    return <SplitAllocatorView data={node.SplitAllocator} onShareCard={handlers.onShareCard} />;
  }
  if ('TimeSlotPicker' in node) return <TimeSlotPickerView data={node.TimeSlotPicker} />;
  if ('VerifiedPayTrigger' in node) {
    return (
      <VerifiedPayTriggerView
        data={node.VerifiedPayTrigger}
        onExecutePayment={handlers.onExecutePayment}
      />
    );
  }
  if ('SubscriptionGuard' in node) {
    return (
      <SubscriptionGuardView
        data={node.SubscriptionGuard}
        onControlSubscription={handlers.onControlSubscription}
      />
    );
  }
  if ('TimelineStream' in node) return <TimelineStreamView data={node.TimelineStream} />;
  if ('ProjectMicroAction' in node) {
    return (
      <ProjectMicroActionView
        data={node.ProjectMicroAction}
        onToggleProject={handlers.onToggleProject}
      />
    );
  }
  if ('PriceComparator' in node) {
    return (
      <PriceComparatorView
        data={node.PriceComparator}
        onCreateVirtualCard={handlers.onCreateVirtualCard}
        onVirtualCardCreated={handlers.onVirtualCardCreated}
      />
    );
  }
  if ('FilteredList' in node) return <FilteredListView data={node.FilteredList} />;
  if ('QrPayBadge' in node) return <QrPayBadgeView data={node.QrPayBadge} />;
  if ('AlertBanner' in node) {
    return <AlertBannerView data={node.AlertBanner} onRunIntent={handlers.onRunIntent} />;
  }
  if ('ProgressSkeleton' in node) return <ProgressSkeletonView data={node.ProgressSkeleton} />;
  if ('ActionChipRow' in node) {
    return <ActionChipRowView data={node.ActionChipRow} onRunIntent={handlers.onRunIntent} />;
  }
  if ('WeatherWidget' in node) return <WeatherWidgetView data={node.WeatherWidget} />;
  if ('CalculatorCard' in node) return <CalculatorCardView data={node.CalculatorCard} />;
  if ('QuizCard' in node) {
    return <QuizCardView data={node.QuizCard} onTriggerIntent={handlers.onRunIntent} />;
  }
  if ('KnowledgeCard' in node) return <KnowledgeCardView data={node.KnowledgeCard} />;
  if ('DataTable' in node) return <DataTableView data={node.DataTable} />;
  if ('PermissionGateCard' in node) {
    return (
      <PermissionGateView
        data={node.PermissionGateCard}
        onResolvePermission={handlers.onResolvePermission}
      />
    );
  }
  return null;
};
