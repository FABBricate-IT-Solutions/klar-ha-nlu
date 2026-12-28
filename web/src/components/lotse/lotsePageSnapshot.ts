import type { TrainerPageContext } from "../../types";

type PageSnapshot = Pick<TrainerPageContext, "search" | "domain" | "visible_entities" | "visible_total"> & {
  tab: string;
  subview?: string;
};

let currentSnapshot: PageSnapshot | null = null;

export function publishLotsePageSnapshot(snapshot: PageSnapshot): void {
  currentSnapshot = snapshot;
}

export function clearLotsePageSnapshot(tab: string, subview?: string): void {
  if (currentSnapshot && currentSnapshot.tab === tab && currentSnapshot.subview === subview) {
    currentSnapshot = null;
  }
}

export function mergeLotsePageContext(base?: TrainerPageContext): TrainerPageContext | undefined {
  if (!base) return undefined;
  if (!currentSnapshot || currentSnapshot.tab !== base.tab || currentSnapshot.subview !== base.subview) {
    return base;
  }
  return {
    ...base,
    search: currentSnapshot.search || undefined,
    domain: currentSnapshot.domain || undefined,
    visible_entities: currentSnapshot.visible_entities?.length ? currentSnapshot.visible_entities.slice(0, 12) : undefined,
    visible_total: currentSnapshot.visible_total,
  };
}
