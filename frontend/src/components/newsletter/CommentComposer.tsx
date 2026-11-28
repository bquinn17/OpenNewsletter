import { X } from "lucide-react";
import { useEffect, useRef, useState, type ClipboardEvent, type DragEvent } from "react";
import clsx from "clsx";
import { apiErrorMessage } from "../../api/client";
import { useAddComment } from "../../api/mutations";
import { env } from "../../env";
import { giphyToken, type GiphyGif } from "../../giphy/giphyClient";
import { giphyPausedSubtitle, useGiphyCooldown } from "../../state/giphyLimit";
import { isFileDrag } from "../../utils/dragDrop";
import { Button } from "../ui/Button";
import { AttachMenu, type AttachMenuHandle, type AttachMenuItem } from "../responses/AttachMenu";
import { GiphyPicker } from "../responses/GiphyPicker";
import {
  ImageUploader,
  type ImageUploaderHandle,
  type UploaderImage,
} from "../responses/ImageUploader";
import { COUNTER_THRESHOLD, MAX_BODY_CHARS } from "./commentFormatting";

type Props = {
  groupId: string;
  cycleId: string;
  questionId: string;
  responseId: string;
  onPosted?: () => void;
};

/**
 * Collapsed to a one-line "Add a comment…" button (`docs/design/frontend.md` §7.2). Tapping it
 * expands a focused textarea with the "+" attach menu for a photo or GIF. Collapses back on a
 * successful post or Cancel.
 */
export function CommentComposer({ groupId, cycleId, questionId, responseId, onPosted }: Props) {
  const [expanded, setExpanded] = useState(false);
  const [body, setBody] = useState("");
  const [images, setImages] = useState<UploaderImage[]>([]);
  const [gif, setGif] = useState<GiphyGif | null>(null);
  const [gifPickerOpen, setGifPickerOpen] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  // Bumped after a post to remount the uploader: it owns its image list, and
  // the posted image would otherwise stay in its single slot.
  const [uploaderKey, setUploaderKey] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const addComment = useAddComment(groupId, cycleId, questionId);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const uploaderRef = useRef<ImageUploaderHandle>(null);
  const attachMenuRef = useRef<AttachMenuHandle>(null);
  const { rateLimited: giphyRateLimited, retryIn: giphyRetryIn } = useGiphyCooldown();

  useEffect(() => {
    if (expanded) textareaRef.current?.focus();
  }, [expanded]);

  const readyImage = images.find((img) => img.status === "ready");
  const uploading = images.some((img) => img.status === "uploading" || img.status === "processing");
  const trimmed = body.trim();
  // The GIF token is appended on send, so it counts toward the backend's limit too.
  const withGif = gif ? `${trimmed}${trimmed ? "\n\n" : ""}${giphyToken(gif)}` : trimmed;
  const sentLength = gif ? withGif.length : body.length;
  const tooLong = withGif.length > MAX_BODY_CHARS;
  const canPost =
    (!!trimmed || !!readyImage || !!gif) && !tooLong && !uploading && !addComment.isPending;

  function collapse() {
    setExpanded(false);
    setBody("");
    setImages([]);
    setGif(null);
    setGifPickerOpen(false);
    setUploaderKey((k) => k + 1);
    setError(null);
  }

  async function submit() {
    if (!canPost) return;
    setError(null);
    try {
      await addComment.mutateAsync({
        responseId,
        body: {
          body: withGif,
          ...(readyImage ? { imageMediaId: readyImage.imageId } : {}),
        },
      });
      collapse();
      onPosted?.();
    } catch (err) {
      setError(apiErrorMessage(err, "Couldn't post your comment — try again."));
    }
  }

  // Only a file drag is ours: a text drag falls through to the textarea's own drop.
  function handleDragOver(e: DragEvent<HTMLDivElement>) {
    if (!isFileDrag(e)) return;
    e.preventDefault();
    setDragOver(true);
  }

  function handleDrop(e: DragEvent<HTMLDivElement>) {
    setDragOver(false);
    if (!isFileDrag(e)) return;
    e.preventDefault();
    uploaderRef.current?.acceptFiles(Array.from(e.dataTransfer.files));
  }

  function handlePaste(e: ClipboardEvent<HTMLTextAreaElement>) {
    const files = Array.from(e.clipboardData?.files ?? []).filter((f) =>
      f.type.startsWith("image/"),
    );
    if (files.length > 0) uploaderRef.current?.acceptFiles(files);
  }

  if (!expanded) {
    return (
      <button
        type="button"
        onClick={() => setExpanded(true)}
        className="mt-2 w-full rounded-2xl border border-line bg-cream px-3 py-2 text-left text-sm text-inkmuted motion-safe:active:scale-[.99]"
      >
        Add a comment…
      </button>
    );
  }

  const imageAtLimit = images.length >= 1;
  const attachItems: AttachMenuItem[] = [
    {
      key: "photo",
      icon: "📷",
      label: "Photo",
      subtitle: imageAtLimit ? "Already attached" : "Attach a photo",
      disabled: imageAtLimit,
      onSelect: () => uploaderRef.current?.openPicker(),
    },
  ];
  if (env.giphyApiKey) {
    attachItems.push({
      key: "gif",
      icon: "GIF",
      label: "GIF",
      subtitle: giphyRateLimited
        ? giphyPausedSubtitle(giphyRetryIn)
        : gif
          ? "Already attached"
          : "Search GIPHY",
      disabled: !!gif || giphyRateLimited,
      onSelect: () => setGifPickerOpen(true),
    });
  }

  return (
    <div
      className="relative mt-2 space-y-2"
      onDragOver={handleDragOver}
      onDragLeave={() => setDragOver(false)}
      onDrop={handleDrop}
    >
      {dragOver && (
        <div className="absolute inset-0 z-10 flex items-center justify-center rounded-2xl bg-grape/10 text-sm font-semibold text-grape-ink">
          Drop to attach
        </div>
      )}
      <label htmlFor={`compose-comment-${responseId}`} className="sr-only">
        Add a comment
      </label>
      <textarea
        ref={textareaRef}
        id={`compose-comment-${responseId}`}
        value={body}
        onChange={(e) => setBody(e.target.value.slice(0, MAX_BODY_CHARS))}
        onPaste={handlePaste}
        placeholder="Add a comment…"
        maxLength={MAX_BODY_CHARS}
        className="min-h-[44px] w-full rounded-2xl border border-line bg-cream px-3 py-2 text-sm focus:ring-2 focus:ring-coral/30"
      />
      {sentLength > COUNTER_THRESHOLD && (
        <div className={clsx("text-right text-xs", tooLong ? "text-danger" : "text-inkmuted")}>
          {sentLength}/{MAX_BODY_CHARS}
          {tooLong && " · too long to post with this GIF"}
        </div>
      )}
      <ImageUploader
        key={uploaderKey}
        ref={uploaderRef}
        groupId={groupId}
        cycleId={cycleId}
        questionId={questionId}
        purpose="comment"
        maxImages={1}
        onChange={setImages}
        inputLabel="Add a photo"
      />
      {gif && (
        <div className="flex items-center gap-2 rounded-2xl border border-line bg-cream p-2 text-xs">
          <img
            src={gif.stillUrl || gif.videoUrl}
            alt={gif.title}
            referrerPolicy="no-referrer"
            crossOrigin="anonymous"
            className="h-10 w-10 rounded-lg object-cover"
          />
          <span className="flex-1 truncate font-semibold text-ink">{gif.title || "GIF"}</span>
          <button
            type="button"
            onClick={() => setGif(null)}
            aria-label="Remove GIF"
            className="grid h-6 w-6 place-items-center rounded-full bg-ink text-cream"
          >
            <X aria-hidden className="h-3.5 w-3.5" />
          </button>
        </div>
      )}
      {error && (
        <p role="alert" className="text-xs font-semibold text-danger">
          {error}
        </p>
      )}
      <div className="flex items-center justify-between gap-2">
        <AttachMenu ref={attachMenuRef} items={attachItems} ariaLabel="Add a photo or GIF" />
        <div className="flex items-center gap-2">
          <button type="button" onClick={collapse} className="text-xs font-semibold text-inkmuted">
            Cancel
          </button>
          <Button type="button" size="sm" onClick={() => void submit()} disabled={!canPost}>
            {addComment.isPending ? "Posting…" : "Post"}
          </Button>
        </div>
      </div>

      {gifPickerOpen && (
        <GiphyPicker
          anchorRef={{ current: attachMenuRef.current?.getAnchorEl() ?? null }}
          onPick={(picked) => {
            setGif(picked);
            setGifPickerOpen(false);
          }}
          onClose={() => setGifPickerOpen(false)}
        />
      )}
    </div>
  );
}
