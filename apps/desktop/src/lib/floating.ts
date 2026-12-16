// Positions a floating layer (dropdown list, date picker, suggestions) next to
// its anchor. The layer is rendered into <body> (a portal) with
// `position: fixed`, so a scrolling panel or a dialog's `overflow: hidden`
// never clips it. It opens below the anchor and flips above when there is
// not enough room; it is kept inside the window sideways and follows the
// anchor when anything scrolls or the window resizes.

import { useLayoutEffect, type RefObject } from "react";
import { clamp } from "./utils";

/** Space kept from the window's edges. */
const EDGE = 8;

export interface FloatingOptions {
  /** Gap between anchor and layer. */
  offset?: number;
  /** Layer at least as wide as the anchor. */
  matchWidth?: boolean;
  /** Align the layer's right edge with the anchor's (default: left edges). */
  alignEnd?: boolean;
  /** Place the layer along the bottom edge in the phone layout. */
  phoneSheet?: boolean;
}

export function placeFloating(anchor: HTMLElement, layer: HTMLElement, opts: FloatingOptions = {}): void {
  const { offset = 6, matchWidth = false, alignEnd = false, phoneSheet = false } = opts;
  const a = anchor.getBoundingClientRect();
  const viewport = window.visualViewport;
  const x = viewport?.offsetLeft ?? 0;
  const y = viewport?.offsetTop ?? 0;
  const width = viewport?.width ?? window.innerWidth;
  const height = viewport?.height ?? window.innerHeight;
  const leftEdge = x + EDGE;
  const rightEdge = x + width - EDGE;
  const topEdge = y + EDGE;
  const bottomEdge = y + height - EDGE;
  const roomWidth = Math.max(0, rightEdge - leftEdge);
  const roomHeight = Math.max(0, bottomEdge - topEdge);
  const sheet = phoneSheet && document.documentElement.dataset.layout === "phone";
  layer.style.setProperty("--floating-max-width", `${roomWidth}px`);
  if (matchWidth) layer.style.minWidth = `${Math.min(a.width, roomWidth)}px`;
  layer.style.maxHeight = "";
  const natural = layer.getBoundingClientRect().height;
  const below = bottomEdge - a.bottom - offset;
  const above = a.top - offset - topEdge;
  const up = !sheet && natural > below && above > below;
  const room = sheet ? roomHeight : Math.min(roomHeight, Math.max(Math.min(natural, 120), up ? above : below));
  if (natural > room) layer.style.maxHeight = `${room}px`;
  const box = layer.getBoundingClientRect();
  const top = sheet ? bottomEdge - box.height : up ? a.top - offset - box.height : a.bottom + offset;
  const left = sheet ? x + (width - box.width) / 2 : alignEnd ? a.right - box.width : a.left;
  layer.style.top = `${clamp(top, topEdge, Math.max(topEdge, bottomEdge - box.height))}px`;
  layer.style.left = `${clamp(left, leftEdge, Math.max(leftEdge, rightEdge - box.width))}px`;
  layer.dataset.side = sheet ? "sheet" : up ? "top" : "bottom";
}

/** Keeps `layerRef` placed at `anchorRef` while `open`. */
export function useFloating(
  anchorRef: RefObject<HTMLElement | null>,
  layerRef: RefObject<HTMLElement | null>,
  open: boolean,
  opts: FloatingOptions = {},
): void {
  const { offset, matchWidth, alignEnd, phoneSheet } = opts;
  useLayoutEffect(() => {
    if (!open) return;
    const update = () => {
      const anchor = anchorRef.current;
      const layer = layerRef.current;
      if (anchor && layer) placeFloating(anchor, layer, { offset, matchWidth, alignEnd, phoneSheet });
    };
    update();
    const onScroll = (e: Event) => {
      // Scrolling inside the layer itself (a long list) must not move it.
      if (layerRef.current && e.target instanceof Node && layerRef.current.contains(e.target)) return;
      update();
    };
    window.addEventListener("resize", update);
    window.addEventListener("scroll", onScroll, true);
    const viewport = window.visualViewport;
    viewport?.addEventListener("resize", update);
    viewport?.addEventListener("scroll", update);
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(update);
    if (layerRef.current) observer?.observe(layerRef.current);
    if (anchorRef.current) observer?.observe(anchorRef.current);
    return () => {
      window.removeEventListener("resize", update);
      window.removeEventListener("scroll", onScroll, true);
      viewport?.removeEventListener("resize", update);
      viewport?.removeEventListener("scroll", update);
      observer?.disconnect();
    };
  }, [open, anchorRef, layerRef, offset, matchWidth, alignEnd, phoneSheet]);
}
