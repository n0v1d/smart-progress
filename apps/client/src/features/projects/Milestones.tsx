import type { Journey, Milestone, MilestoneFields } from "@momentum/shared-types";
import { Button, Input } from "@momentum/ui";
import { type FormEvent, useId, useState } from "react";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { formatDay } from "../journeys/format";
import { MomentumLine } from "../journeys/MomentumLine";
import { milestonesKey, useListChange, useMilestones } from "./queries";

export function Milestones({ journey }: { journey: Journey }) {
  const milestones = useMilestones(journey.id);
  const total = (milestones.data?.items ?? []).reduce((sum, m) => sum + m.weight, 0);
  return (
    <>
      <Loading query={milestones} />
      {milestones.data && (
        <div className="flex flex-col gap-3">
          {milestones.data.items.length === 0 && (
            <p className="text-muted">Big stages of the work, each with its share of the whole.</p>
          )}
          {milestones.data.overall && (
            <p className="text-muted tabular-nums">{milestones.data.overall}% across milestones</p>
          )}
          <ul className="flex flex-col gap-3">
            {milestones.data.items.map((milestone) => (
              <Row key={milestone.id} journeyId={journey.id} milestone={milestone} total={total} />
            ))}
          </ul>
          <AddMilestone journeyId={journey.id} />
        </div>
      )}
    </>
  );
}

function Row({
  journeyId,
  milestone,
  total,
}: {
  journeyId: string;
  milestone: Milestone;
  total: number;
}) {
  const [editing, setEditing] = useState(false);
  const remove = useListChange(milestonesKey(journeyId), (id: string, key) =>
    dataFrom(
      api.DELETE("/api/v1/milestones/{id}", {
        params: { path: { id }, header: idempotent(key) },
      }),
    ),
  );
  const share = total > 0 ? Math.round((milestone.weight / total) * 100) : 0;

  return (
    <li className="flex flex-col gap-1">
      <div className="flex items-center gap-2">
        <div className="min-w-0 flex-1">
          <p className="select-text">{milestone.title}</p>
          <p className="text-muted text-xs tabular-nums">
            {milestone.percent}% done · {share}% of the whole
            {milestone.due_date && ` · Due ${formatDay(milestone.due_date)}`}
          </p>
        </div>
        <Button
          variant="ghost"
          aria-label={`Update ${milestone.title}`}
          aria-expanded={editing}
          onClick={() => setEditing(!editing)}
        >
          Update
        </Button>
      </div>
      <MomentumLine label={`${milestone.title} progress`} percent={milestone.percent} />
      {editing && (
        <div className="flex flex-col items-start gap-2">
          <MilestoneForm
            journeyId={journeyId}
            milestone={milestone}
            onDone={() => setEditing(false)}
          />
          <ConfirmButton
            variant="ghost"
            label="Delete milestone"
            title={`Delete ${milestone.title}?`}
            detail="The overall percentage is worked out again without it."
            confirmLabel="Delete"
            busy={remove.isPending}
            error={remove.error}
            onConfirm={() => remove.mutate(milestone.id)}
          />
        </div>
      )}
    </li>
  );
}

function MilestoneForm({
  journeyId,
  milestone,
  onDone,
}: {
  journeyId: string;
  milestone: Milestone;
  onDone: () => void;
}) {
  const id = useId();
  const [title, setTitle] = useState(milestone.title);
  const [percent, setPercent] = useState(String(milestone.percent));
  const [weight, setWeight] = useState(String(milestone.weight));
  const [due, setDue] = useState(milestone.due_date ?? "");
  const [revision] = useState(milestone.revision);
  const save = useListChange(
    milestonesKey(journeyId),
    (body: { base_revision: number; milestone: MilestoneFields }, key) =>
      dataFrom(
        api.PUT("/api/v1/milestones/{id}", {
          params: { path: { id: milestone.id }, header: idempotent(key) },
          body,
        }),
      ),
  );

  function submit(event: FormEvent) {
    event.preventDefault();
    save.mutate(
      {
        base_revision: revision,
        milestone: {
          title: title.trim(),
          percent: Number(percent),
          weight: Number(weight),
          due_date: due || null,
        },
      },
      { onSuccess: onDone },
    );
  }

  return (
    <form className="flex w-full flex-col gap-2" onSubmit={submit}>
      <Input
        aria-label="Title"
        maxLength={200}
        value={title}
        onChange={(event) => setTitle(event.target.value)}
      />
      <div className="flex flex-wrap items-center gap-2">
        <label htmlFor={`${id}-done`}>Done %</label>
        <Input
          id={`${id}-done`}
          type="number"
          min={0}
          max={100}
          className="w-20"
          value={percent}
          onChange={(event) => setPercent(event.target.value)}
        />
        <label htmlFor={`${id}-weight`}>Weight</label>
        <Input
          id={`${id}-weight`}
          type="number"
          min={1}
          max={1000}
          className="w-20"
          value={weight}
          onChange={(event) => setWeight(event.target.value)}
        />
        <Input
          type="date"
          aria-label="Due date"
          className="w-38"
          value={due}
          onChange={(event) => setDue(event.target.value)}
        />
        <Button type="submit" disabled={save.isPending || !title.trim()}>
          Save milestone
        </Button>
      </div>
      <ErrorNote error={save.error} />
    </form>
  );
}

function AddMilestone({ journeyId }: { journeyId: string }) {
  const [title, setTitle] = useState("");
  const [weight, setWeight] = useState("");
  const add = useListChange(milestonesKey(journeyId), (body: MilestoneFields, key) =>
    dataFrom(
      api.POST("/api/v1/journeys/{id}/milestones", {
        params: { path: { id: journeyId }, header: idempotent(key) },
        body,
      }),
    ),
  );

  function submit(event: FormEvent) {
    event.preventDefault();
    if (!title.trim() || !Number(weight)) return;
    add.mutate(
      { title: title.trim(), weight: Number(weight), percent: 0, due_date: null },
      {
        onSuccess: () => {
          setTitle("");
          setWeight("");
        },
      },
    );
  }

  return (
    <form className="flex flex-col gap-1" onSubmit={submit}>
      <div className="flex flex-wrap items-center gap-2">
        <Input
          aria-label="New milestone"
          placeholder="New milestone"
          className="min-w-40 flex-1"
          maxLength={200}
          value={title}
          onChange={(event) => setTitle(event.target.value)}
        />
        <Input
          type="number"
          aria-label="Weight of the new milestone"
          placeholder="Weight"
          min={1}
          max={1000}
          className="w-24"
          value={weight}
          onChange={(event) => setWeight(event.target.value)}
        />
        <Button
          type="submit"
          variant="secondary"
          disabled={add.isPending || !title.trim() || !weight}
        >
          Add milestone
        </Button>
      </div>
      <ErrorNote error={add.error} />
    </form>
  );
}
