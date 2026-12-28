import type { User } from "@momentum/shared-types";
import { Button } from "@momentum/ui";
import { useMutation } from "@tanstack/react-query";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { JourneyForm } from "./JourneyForm";

/** The last step of first run. Creating a journey is optional. */
export function FirstJourney({ user, onDone }: { user: User; onDone: (user: User) => void }) {
  const finish = useMutation({
    mutationFn: () => dataFrom(api.PATCH("/api/v1/me", { body: { onboarding_complete: true } })),
    onSuccess: onDone,
    networkMode: "always",
  });

  return (
    <main className="mx-auto max-w-2xl p-8">
      <h1 className="font-semibold text-[28px] leading-9">Add your first journey</h1>
      <p className="mt-2 mb-6 text-muted">
        Something you want to finish or keep doing. You can add more later.
      </p>
      <JourneyForm
        user={user}
        submitLabel="Create journey"
        onSaved={() => finish.mutate()}
        secondary={
          <Button variant="secondary" disabled={finish.isPending} onClick={() => finish.mutate()}>
            Skip for now
          </Button>
        }
      />
      <div className="mt-3">
        <ErrorNote error={finish.error} />
      </div>
    </main>
  );
}
