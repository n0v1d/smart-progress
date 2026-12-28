import type { Idea, IdeaFields, User } from "@momentum/shared-types";
import { Button, cn, Field, Input, Select } from "@momentum/ui";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Gauge, Lightbulb, Pencil, Plus, Rocket, Target } from "lucide-react";
import { type FormEvent, type ReactNode, useState } from "react";
import { useNavigate, useParams } from "react-router";
import { ConfirmButton, ErrorNote } from "../../components";
import { api, dataFrom, ensureOk } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { accentStyle, ICONS } from "../journeys/catalog";
import { plural } from "../journeys/format";
import { IconPicker } from "../journeys/IconPicker";
import { JourneyForm } from "../journeys/JourneyForm";
import { useRefresh } from "../journeys/queries";
import { Chip, Empty, IconButton } from "../ui/bits";

const ideasKey = ["user", "ideas"];
const DIFFICULTY: Record<string, string> = { easy: "Easy", medium: "Medium", hard: "Hard" };

function useIdeas() {
  return useQuery({
    queryKey: ideasKey,
    queryFn: () => dataFrom(api.GET("/api/v1/ideas")),
    networkMode: "always",
    retry: 1,
  });
}

export function IdeasPage() {
  const ideas = useIdeas();
  const [adding, setAdding] = useState(false);
  const data = ideas.data;

  return (
    <>
      <div className="mb-5 flex items-center justify-between gap-4">
        <h1 className="font-semibold text-2xl">Ideas</h1>
        {data && (
          <Chip
            icon={Target}
            value={`${data.active}/${data.active_limit}`}
            label={`${data.active} of ${data.active_limit} journeys in progress`}
            className="mr-auto"
          />
        )}
        {!adding && (
          <Button onClick={() => setAdding(true)}>
            <Plus />
            New idea
          </Button>
        )}
      </div>
      <Loading query={ideas} />
      {data && (
        <div className="flex flex-col gap-4">
          {data.active >= data.active_limit && (
            <p className="tile flex items-center gap-3 border-warning p-4">
              <Gauge className="size-5 shrink-0 text-warning" />
              {plural(data.active, "journey")} in progress, which is your limit. Finish or pause one
              first.
            </p>
          )}
          {adding && <IdeaForm onDone={() => setAdding(false)} />}
          {data.items.length === 0 && !adding && (
            <Empty icon={Lightbulb} title="Park the things you might do one day" />
          )}
          <ul className="grid grid-cols-2 items-start gap-3">
            {data.items.map((idea) => (
              <IdeaRow key={idea.id} idea={idea} />
            ))}
          </ul>
        </div>
      )}
    </>
  );
}

function IdeaRow({ idea }: { idea: Idea }) {
  const navigate = useNavigate();
  const refresh = useRefresh();
  const client = useQueryClient();
  const operation = useOperationKey();
  const [editing, setEditing] = useState(false);
  const [linkError, setLinkError] = useState<unknown>(null);
  const Icon = ICONS[idea.icon] ?? Target;
  const remove = useMutation({
    mutationFn: () =>
      ensureOk(
        api.DELETE("/api/v1/journeys/{id}", {
          params: { path: { id: idea.id }, header: idempotent(operation.keyFor(idea.id)) },
        }),
      ),
    onSuccess: () => {
      operation.done();
      refresh();
      client.invalidateQueries({ queryKey: ideasKey });
    },
    networkMode: "always",
  });
  const facts = [
    idea.category,
    idea.priority !== "normal" && `${idea.priority === "high" ? "High" : "Low"} priority`,
    idea.difficulty && DIFFICULTY[idea.difficulty],
    idea.estimated_cost && `About ${idea.estimated_cost} ${idea.currency ?? ""}`,
    idea.skills.length > 0 && `Needs ${idea.skills.join(", ")}`,
  ].filter(Boolean);

  return (
    <li
      className={cn("tile rise flex flex-col gap-3 p-4", editing && "col-span-2")}
      style={accentStyle(idea.accent)}
    >
      <div className="flex items-center gap-3">
        <span className="grid size-12 shrink-0 place-items-center rounded-full bg-sunken">
          <Icon className="size-6 text-(--accent)" />
        </span>
        <p className="min-w-0 flex-1 select-text truncate font-semibold">{idea.name}</p>
        <IconButton
          variant="ghost"
          label={`Edit ${idea.name}`}
          aria-expanded={editing}
          onClick={() => setEditing(!editing)}
        >
          <Pencil />
        </IconButton>
        <IconButton
          variant="primary"
          label={`Start ${idea.name}`}
          onClick={() => navigate(`/ideas/${idea.id}/start`)}
        >
          <Rocket />
        </IconButton>
      </div>
      {facts.length > 0 && (
        <p className="flex flex-wrap gap-1.5">
          {facts.map((fact) => (
            <span key={String(fact)} className="rounded-full bg-sunken px-2 py-0.5 text-xs">
              {fact}
            </span>
          ))}
        </p>
      )}
      {idea.description && (
        <p className="line-clamp-2 select-text whitespace-pre-wrap text-muted">
          {idea.description}
        </p>
      )}
      {idea.notes && editing && (
        <p className="select-text whitespace-pre-wrap text-muted">{idea.notes}</p>
      )}
      {idea.links.length > 0 && (
        <p className="flex flex-wrap gap-3">
          {idea.links.map((link) => (
            <button
              key={`${link.title} ${link.url}`}
              type="button"
              title={link.url}
              className="cursor-default rounded-control text-primary hover:underline focus-visible:outline-2 focus-visible:outline-primary"
              onClick={() => openUrl(link.url).catch(setLinkError)}
            >
              {link.title}
            </button>
          ))}
        </p>
      )}
      <ErrorNote error={linkError} />
      {editing && (
        <div className="flex flex-col items-start gap-2">
          <IdeaForm idea={idea} onDone={() => setEditing(false)} />
          <ConfirmButton
            variant="ghost"
            label="Delete idea"
            title={`Delete ${idea.name}?`}
            detail="It leaves the vault for good."
            confirmLabel="Delete"
            busy={remove.isPending}
            error={remove.error}
            onConfirm={() => remove.mutate()}
          />
        </div>
      )}
    </li>
  );
}

function IdeaForm({ idea, onDone }: { idea?: Idea; onDone: () => void }) {
  const client = useQueryClient();
  const refresh = useRefresh();
  const operation = useOperationKey();
  const [fields, setFields] = useState({
    name: idea?.name ?? "",
    icon: idea?.icon ?? "target",
    description: idea?.description ?? "",
    category: idea?.category ?? "",
    priority: idea?.priority ?? "normal",
    difficulty: idea?.difficulty ?? "",
    estimated_cost: idea?.estimated_cost ?? "",
    currency: idea?.currency ?? "INR",
    skills: idea?.skills.join(", ") ?? "",
    notes: idea?.notes ?? "",
    link: idea?.links[0]?.url ?? "",
  });
  const [revision] = useState(idea?.revision ?? 0);
  const set = (change: Partial<typeof fields>) => setFields({ ...fields, ...change });

  const save = useMutation({
    mutationFn: () => {
      const { skills, link, ...rest } = fields;
      /* This form edits the first link; any others stay as they were. */
      const others = idea?.links.slice(1) ?? [];
      const first = link.trim()
        ? [{ title: idea?.links[0]?.url === link ? idea.links[0].title : "", url: link.trim() }]
        : [];
      const body: IdeaFields = {
        ...rest,
        category: rest.category.trim() || null,
        difficulty: rest.difficulty || null,
        estimated_cost: rest.estimated_cost.trim() || null,
        currency: rest.estimated_cost.trim() ? rest.currency : null,
        skills: skills
          .split(",")
          .map((skill) => skill.trim())
          .filter(Boolean),
        accent: idea?.accent ?? "indigo",
        links: [...first, ...others],
      };
      if (idea) {
        const update = { base_revision: revision, idea: body };
        return dataFrom(
          api.PUT("/api/v1/ideas/{id}", {
            params: { path: { id: idea.id }, header: idempotent(operation.keyFor(update)) },
            body: update,
          }),
        );
      }
      return dataFrom(
        api.POST("/api/v1/ideas", {
          params: { header: idempotent(operation.keyFor(body)) },
          body,
        }),
      );
    },
    onSuccess: () => {
      operation.done();
      refresh();
      client.invalidateQueries({ queryKey: ideasKey });
      onDone();
    },
    networkMode: "always",
  });

  function submit(event: FormEvent) {
    event.preventDefault();
    save.mutate();
  }
  const prefix = idea?.id ?? "new";

  return (
    <form
      aria-label={idea ? `Edit ${idea.name}` : "New idea"}
      className="flex w-full flex-col gap-3 rounded-card border border-border p-4"
      onSubmit={submit}
    >
      <Field
        id={`${prefix}-name`}
        label="Title"
        maxLength={120}
        value={fields.name}
        onChange={(event) => set({ name: event.target.value })}
      />
      <IconPicker
        input={(name) => ({
          name: `${prefix}-icon`,
          checked: fields.icon === name,
          onChange: () => set({ icon: name }),
        })}
      />
      <Area id={`${prefix}-description`} label="Description">
        <textarea
          id={`${prefix}-description`}
          rows={2}
          maxLength={2000}
          className={AREA}
          value={fields.description}
          onChange={(event) => set({ description: event.target.value })}
        />
      </Area>
      <div className="grid grid-cols-3 gap-3">
        <Field
          id={`${prefix}-category`}
          label="Category"
          maxLength={40}
          value={fields.category}
          onChange={(event) => set({ category: event.target.value })}
        />
        <Area id={`${prefix}-priority`} label="Priority">
          <Select
            id={`${prefix}-priority`}
            value={fields.priority}
            onChange={(event) => set({ priority: event.target.value })}
          >
            <option value="high">High</option>
            <option value="normal">Normal</option>
            <option value="low">Low</option>
          </Select>
        </Area>
        <Area id={`${prefix}-difficulty`} label="Difficulty">
          <Select
            id={`${prefix}-difficulty`}
            value={fields.difficulty}
            onChange={(event) => set({ difficulty: event.target.value })}
          >
            <option value="">Not sure</option>
            <option value="easy">Easy</option>
            <option value="medium">Medium</option>
            <option value="hard">Hard</option>
          </Select>
        </Area>
      </div>
      <div className="flex items-end gap-2">
        <Field
          id={`${prefix}-cost`}
          label="Estimated cost"
          inputMode="decimal"
          value={fields.estimated_cost}
          onChange={(event) => set({ estimated_cost: event.target.value })}
        />
        <Input
          aria-label="Currency"
          className="w-20"
          maxLength={3}
          value={fields.currency}
          onChange={(event) => set({ currency: event.target.value.toUpperCase() })}
        />
      </div>
      <Field
        id={`${prefix}-skills`}
        label="Skills it needs"
        placeholder="soldering, CAD"
        value={fields.skills}
        onChange={(event) => set({ skills: event.target.value })}
      />
      <Field
        id={`${prefix}-link`}
        label="Resource link"
        placeholder="https://"
        value={fields.link}
        onChange={(event) => set({ link: event.target.value })}
      />
      <Area id={`${prefix}-notes`} label="Notes">
        <textarea
          id={`${prefix}-notes`}
          rows={3}
          maxLength={4000}
          className={AREA}
          value={fields.notes}
          onChange={(event) => set({ notes: event.target.value })}
        />
      </Area>
      <ErrorNote error={save.error} />
      <div className="flex gap-2">
        <Button type="submit" disabled={save.isPending || !fields.name.trim()}>
          Save idea
        </Button>
        <Button variant="secondary" onClick={onDone}>
          Cancel
        </Button>
      </div>
    </form>
  );
}

const AREA =
  "rounded-control border border-border bg-surface px-3 py-2 text-sm text-text focus-visible:outline-2 focus-visible:outline-primary";

function Area({ id, label, children }: { id: string; label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="font-semibold">
        {label}
      </label>
      {children}
    </div>
  );
}

/** Choosing how an idea will be measured, which turns it into a journey. */
export function StartIdeaPage({ user }: { user: User }) {
  const { id } = useParams();
  const navigate = useNavigate();
  const client = useQueryClient();
  const ideas = useIdeas();
  const idea = ideas.data?.items.find((item) => item.id === id);

  return (
    <>
      <h1 className="mb-6 font-semibold text-xl">Start an idea</h1>
      <Loading query={ideas} />
      {idea && (
        <JourneyForm
          user={user}
          idea={idea}
          submitLabel="Start journey"
          onSaved={(journey) => {
            client.invalidateQueries({ queryKey: ideasKey });
            navigate(`/journeys/${journey.id}`);
          }}
          secondary={
            <Button variant="secondary" onClick={() => navigate("/ideas")}>
              Cancel
            </Button>
          }
        />
      )}
    </>
  );
}
