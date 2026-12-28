import { useQuery } from "@tanstack/react-query";
import { api, dataFrom } from "../../lib/api";

/** Fetched through the core, which holds the token, and shown as local data. */
export function CoverImage({ fileId, className }: { fileId: string; className?: string }) {
  const file = useQuery({
    queryKey: ["user", "file", fileId],
    queryFn: () => dataFrom(api.GET("/api/v1/files/{id}", { params: { path: { id: fileId } } })),
    // A stored file never changes.
    staleTime: Number.POSITIVE_INFINITY,
    networkMode: "always",
  });
  if (!file.data) return null;
  return (
    <img
      src={`data:${file.data.content_type};base64,${file.data.data}`}
      alt=""
      className={className}
    />
  );
}
