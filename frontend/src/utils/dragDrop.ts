import type { DragEvent } from "react";

/**
 * Whether a drag carries files (a photo to attach), rather than text being dragged into a
 * textarea. A composer's drop zone handles only file drags, so a text drag still reaches the
 * textarea's own drop.
 */
export function isFileDrag(e: DragEvent): boolean {
  return Array.from(e.dataTransfer?.types ?? []).includes("Files");
}
