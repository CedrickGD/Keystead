const previewCopies = new WeakMap<Element, () => Promise<void>>();

/** Reuse the preview's Copy action only when the entire generated value is selected. */
export function selectedPreviewCopy(text: string): (() => Promise<void>) | undefined {
  const selection = window.getSelection();
  if (!selection?.rangeCount) return;
  const range = selection.getRangeAt(0);
  for (const preview of document.querySelectorAll("[data-generator-preview]")) {
    if (range.intersectsNode(preview) && preview.textContent === text) return previewCopies.get(preview);
  }
}

/** Renders a password with digits and symbols colour-coded for readability. */
export function PasswordText({ value, className, copyPreview }: { value: string; className?: string; copyPreview?: () => Promise<void> }) {
  const parts: { text: string; kind: "l" | "d" | "s" }[] = [];
  for (const ch of value) {
    const kind = /[0-9]/.test(ch) ? "d" : /[\p{L}]/u.test(ch) ? "l" : "s";
    const last = parts[parts.length - 1];
    if (last && last.kind === kind) last.text += ch;
    else parts.push({ text: ch, kind });
  }
  return (
    <span
      className={`pw-text mono ${className ?? ""}`}
      data-sensitive=""
      data-generator-preview={copyPreview ? "" : undefined}
      ref={(node) => {
        if (node && copyPreview) previewCopies.set(node, copyPreview);
      }}
    >
      {parts.map((part, idx) =>
        part.kind === "l" ? (
          <span key={idx}>{part.text}</span>
        ) : (
          <span key={idx} className={part.kind === "d" ? "pw-digit" : "pw-symbol"}>
            {part.text}
          </span>
        ),
      )}
    </span>
  );
}
