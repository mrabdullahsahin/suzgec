export interface Slice {
  start: number;
  end: number;
  offset: number;
  total: number;
}

/** Sabit yükseklikli satırlarda ekrana girecek aralık. */
export function slice(count: number, rowHeight: number, scrollTop: number, viewport: number, overscan = 6): Slice {
  const first = Math.min(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan), Math.max(0, count - 1));
  const end = Math.min(count, Math.ceil((scrollTop + viewport) / rowHeight) + overscan);
  return { start: first, end: Math.max(end, Math.min(first + 1, count)), offset: first * rowHeight, total: count * rowHeight };
}

/** Satırın görünmesi için gereken kaydırma konumu; zaten görünüyorsa aynı kalır. */
export function reveal(index: number, rowHeight: number, scrollTop: number, viewport: number): number {
  const top = index * rowHeight;
  if (top < scrollTop) return top;
  if (top + rowHeight > scrollTop + viewport) return top + rowHeight - viewport;
  return scrollTop;
}
