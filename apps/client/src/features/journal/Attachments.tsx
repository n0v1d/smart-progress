import type { Attachment, JournalEntry } from "@momentum/shared-types";
import { Button } from "@momentum/ui";
import { useMutation, useQuery } from "@tanstack/react-query";
import { type ChangeEvent, useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { saveDownload } from "../../lib/native";
import { idempotent } from "../../lib/operation";
import { useJournalChange } from "./queries";

const MAX_BYTES = 5 * 1024 * 1024;

const fetchFile = (id: string) =>
  dataFrom(api.GET("/api/v1/attachments/{id}", { params: { path: { id } } }));

const size = (bytes: number) =>
  bytes < 1024 * 1024
    ? `${Math.max(1, Math.round(bytes / 1024))} KB`
    : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

function base64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",")[1] ?? "");
    reader.onerror = () => reject(new Error("The file could not be read."));
    reader.readAsDataURL(file);
  });
}

export function Attachments({ entry }: { entry: JournalEntry }) {
  const [tooBig, setTooBig] = useState(false);
  const add = useJournalChange((body: { name: string; data: string }, key) =>
    dataFrom(
      api.POST("/api/v1/journal/{id}/files", {
        params: { path: { id: entry.id }, header: idempotent(key) },
        body,
      }),
    ),
  );

  async function choose(event: ChangeEvent<HTMLInputElement>) {
    const input = event.target;
    const file = input.files?.[0];
    if (!file) return;
    input.value = "";
    setTooBig(file.size > MAX_BYTES);
    if (file.size > MAX_BYTES) return;
    add.mutate({ name: file.name, data: await base64(file) });
  }

  return (
    <div className="flex flex-col gap-2">
      {entry.files.map((file) => (
        <FileRow key={file.id} entryId={entry.id} file={file} />
      ))}
      <label className="flex items-center gap-2 text-muted text-xs">
        {add.isPending ? "Uploading…" : "Attach a file (up to 5 MB)"}
        <input type="file" disabled={add.isPending} onChange={choose} />
      </label>
      {tooBig && <p role="alert">That file is larger than 5 MB.</p>}
      <ErrorNote error={add.error} />
    </div>
  );
}

function FileRow({ entryId, file }: { entryId: string; file: Attachment }) {
  const picture = file.mime.startsWith("image/");
  const preview = useQuery({
    queryKey: ["user", "attachment", file.id],
    queryFn: () => fetchFile(file.id),
    enabled: picture,
    staleTime: Number.POSITIVE_INFINITY,
    networkMode: "always",
  });
  const save = useMutation({
    mutationFn: async () => {
      const content = await fetchFile(file.id);
      return saveDownload(content.name, content.data);
    },
    networkMode: "always",
  });
  const remove = useJournalChange((fileId: string, key) =>
    dataFrom(
      api.DELETE("/api/v1/journal/{id}/files/{file_id}", {
        params: { path: { id: entryId, file_id: fileId }, header: idempotent(key) },
      }),
    ),
  );

  return (
    <div className="flex flex-col items-start gap-1">
      {preview.data && (
        <img
          src={`data:${preview.data.content_type};base64,${preview.data.data}`}
          alt={file.name}
          className="max-h-64 rounded-card border border-border"
        />
      )}
      <div className="flex items-center gap-2">
        <span className="select-text">{file.name}</span>
        <span className="text-muted text-xs">{size(file.size)}</span>
        <Button
          variant="ghost"
          aria-label={`Save ${file.name} to Downloads`}
          disabled={save.isPending}
          onClick={() => save.mutate()}
        >
          Save
        </Button>
        <Button
          variant="ghost"
          aria-label={`Remove ${file.name}`}
          disabled={remove.isPending}
          onClick={() => remove.mutate(file.id)}
        >
          Remove
        </Button>
      </div>
      {save.data && <p className="text-muted text-xs">Saved to Downloads as {save.data}</p>}
      <ErrorNote error={save.error ?? remove.error} />
    </div>
  );
}
