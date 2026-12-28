import { Button } from "@momentum/ui";
import { ErrorNote } from "../../components";

/** The loading and error states of a page that shows one query. */
export function Loading({
  query,
}: {
  query: { isPending: boolean; isError: boolean; error: unknown; refetch: () => unknown };
}) {
  if (query.isPending) {
    return (
      <div aria-hidden className="flex flex-col gap-3">
        <div className="h-16 animate-pulse rounded-card bg-sunken motion-reduce:animate-none" />
        <div className="h-16 animate-pulse rounded-card bg-sunken motion-reduce:animate-none" />
      </div>
    );
  }
  if (!query.isError) return null;
  return (
    <div className="flex flex-col items-start gap-3">
      <ErrorNote error={query.error} />
      <Button variant="secondary" onClick={() => query.refetch()}>
        Try again
      </Button>
    </div>
  );
}
