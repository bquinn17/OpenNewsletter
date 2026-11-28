import { useRef, useState, type ClipboardEvent, type DragEvent } from "react";
import clsx from "clsx";
import { apiErrorMessage } from "../../api/client";
import { useAddComment } from "../../api/mutations";
import { env } from "../../env";
import { giphyToken, type GiphyGif } from "../../giphy/giphyClient";
import { giphyPausedSubtitle, useGiphyCooldown } from "../../state/giphyLimit";
import { isFileDrag } from "../../utils/dragDrop";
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
};

export function CommentComposer({ groupId, cycleId, questionId, responseId }: Props) {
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
  const uploaderRef = useRef<ImageUploaderHandle>(null);
  const attachMenuRef = useRef<AttachMenuHandle>(null);
  const { rateLimited: giphyRateLimited, retryIn: giphyRetryIn } = useGiphyCooldown();

  const readyImage = images.find((img) => img.status === "ready");
  const uploading = images.some((img) => img.status === "uploading" || img.status === "processing");
  const trimmed = body.trim();
  // The GIF token is appended on send, so it counts toward the backend's limit too.
  const withGif = gif ? `${trimmed}${trimmed ? "\n\n" : ""}${giphyToken(gif)}` : trimmed;
  const sentLength = gif ? withGif.length : body.length;
  const tooLong = withGif.length > MAX_BODY_CHARS;
  const canPost =
    (!!trimmed || !!readyImage || !!gif) && !tooLong && !uploading && !addComment.isPending;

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
      setBody("");
      setImages([]);
      setGif(null);
      setUploaderKey((k) => k + 1);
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
        <div className="absolute inset-0 z-10 flex items-center justify-center rounded-2xl bg-grape/10 text-sm font-semibold text-grape">
          Drop to attach
        </div>
      )}
      <label htmlFor={`compose-comment-${responseId}`} className="sr-only">
        Add a comment
      </label>
      <textarea
        id={`compose-comment-${responseId}`}
        value={body}
        onChange={(e) => setBody(e.target.value.slice(0, MAX_BODY_CHARS))}
        onPaste={handlePaste}
        placeholder="Add a comment…"
        maxLength={MAX_BODY_CHARS}
        className="min-h-[44px] w-full rounded-2xl border border-line bg-cream px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-coral/30"
      />
      {sentLength > COUNTER_THRESHOLD && (
        <div className={clsx("text-right text-xs", tooLong ? "text-coral" : "text-inkmuted")}>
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
            className="grid h-6 w-6 place-items-center rounded-full bg-ink text-xs font-bold text-cream"
          >
            ×
          </button>
        </div>
      )}
      {error && (
        <p role="alert" className="text-xs font-semibold text-coral">
          {error}
        </p>
      )}
      <div className="flex items-center justify-between gap-2">
        <AttachMenu ref={attachMenuRef} items={attachItems} ariaLabel="Add a photo or GIF" />
        <button
          type="button"
          onClick={() => void submit()}
          disabled={!canPost}
          className="rounded-full bg-grape px-4 py-2 text-xs font-bold text-white disabled:cursor-not-allowed disabled:opacity-40"
        >
          {addComment.isPending ? "Posting…" : "Post"}
        </button>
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
