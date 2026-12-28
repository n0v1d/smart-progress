import type { Progression, Reward } from "@momentum/shared-types";
import { Button, cn, Input } from "@momentum/ui";
import { Award, Check, Gift, Lock, Sun, Trophy, X, Zap } from "lucide-react";
import { type FormEvent, useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { formatDay, plural } from "../journeys/format";
import { Chip, Empty, IconButton } from "../ui/bits";
import { Ring } from "../ui/Ring";
import { Tabs } from "../ui/Tabs";
import { Celebration } from "./Celebration";
import { useProgression, useRewardChange } from "./queries";

export function AchievementsPage() {
  const progression = useProgression();
  return (
    <>
      <h1 className="sr-only">Achievements</h1>
      <Celebration />
      <Loading query={progression} />
      {progression.data && <Overview data={progression.data} />}
    </>
  );
}

function Overview({ data }: { data: Progression }) {
  const percent = Math.floor((data.xp_into_level * 100) / data.xp_for_level);
  return (
    <div className="flex flex-col gap-6">
      <section aria-label="Level" className="tile rise flex items-center gap-5 p-5">
        <Ring label="Progress to the next level" percent={percent} size={104} stroke={10}>
          <Trophy className="size-8 text-primary" />
        </Ring>
        <div className="flex flex-col items-start gap-1">
          <span className="font-semibold text-2xl tabular-nums">Level {data.level}</span>
          <span className="text-muted tabular-nums">
            {data.xp_for_level - data.xp_into_level} XP to level {data.level + 1}
          </span>
          <span className="flex gap-1.5">
            <Chip icon={Zap} value={data.xp} label={`${data.xp} XP in all`} />
            {data.today_xp > 0 && (
              <Chip
                icon={Sun}
                value={`+${data.today_xp}`}
                label={`${data.today_xp} XP today`}
                className="text-primary"
              />
            )}
          </span>
        </div>
      </section>

      <Tabs
        label="Achievements sections"
        tabs={[
          { name: "Badges", content: <Badges data={data} /> },
          { name: "Rewards", content: <Rewards rewards={data.rewards} balance={data.balance} /> },
          { name: "Records", content: <Records data={data} /> },
        ]}
      />
    </div>
  );
}

function Badges({ data }: { data: Progression }) {
  return (
    <ul className="grid grid-cols-3 gap-3 lg:grid-cols-4">
      {data.achievements.map((item) => {
        const earned = item.current >= item.target;
        const Icon = earned ? Award : Lock;
        return (
          <li
            key={item.code}
            title={item.description}
            className={cn(
              "tile lift flex flex-col items-center gap-2 p-4 text-center",
              !earned && "text-muted",
            )}
          >
            <Ring
              label={`${item.title} progress`}
              percent={Math.min(100, Math.floor((item.current * 100) / item.target))}
              size={60}
              stroke={5}
            >
              <Icon aria-hidden className={cn("size-6", earned && "text-primary")} />
            </Ring>
            <p className="font-semibold leading-tight">{item.title}</p>
            <p className="text-muted text-xs tabular-nums">
              {earned ? "Earned" : `${item.current} of ${item.target}`}
            </p>
            <span className="sr-only">{item.description}</span>
          </li>
        );
      })}
    </ul>
  );
}

function Records({ data }: { data: Progression }) {
  return (
    <>
      {data.records.length === 0 && data.history.length === 0 && (
        <Empty icon={Trophy} title="No records yet" />
      )}
      {data.records.length > 0 && (
        <dl className="grid grid-cols-3 gap-3">
          {data.records.map((record) => (
            <div
              key={record.label}
              title={record.detail ?? undefined}
              className="tile p-4 text-center"
            >
              <dd className="font-semibold text-xl tabular-nums">{record.value}</dd>
              <dt className="text-muted text-xs">{record.label}</dt>
            </div>
          ))}
        </dl>
      )}
      {data.history.length > 0 && (
        <ul aria-label="Points history" className="tile divide-y divide-border px-4">
          {data.history.map((row) => (
            <li key={row.id} className="flex justify-between gap-4 py-2">
              <span className="min-w-0 truncate">
                {row.title} <span className="text-muted text-xs">{formatDay(row.local_date)}</span>
              </span>
              <span className={cn("tabular-nums", row.amount < 0 && "text-muted")}>
                {row.amount > 0 ? `+${row.amount}` : row.amount}
              </span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Rewards({ rewards, balance }: { rewards: Reward[]; balance: number }) {
  const [title, setTitle] = useState("");
  const [cost, setCost] = useState("500");
  const add = useRewardChange((body: { title: string; cost: number }, key) =>
    dataFrom(api.POST("/api/v1/rewards", { body, params: { header: idempotent(key) } })),
  );
  const claim = useRewardChange((id: string, key) =>
    dataFrom(
      api.POST("/api/v1/rewards/{id}/claim", {
        params: { path: { id }, header: idempotent(key) },
      }),
    ),
  );
  const remove = useRewardChange((id: string, key) =>
    dataFrom(
      api.DELETE("/api/v1/rewards/{id}", { params: { path: { id }, header: idempotent(key) } }),
    ),
  );
  const submit = (event: FormEvent) => {
    event.preventDefault();
    add.mutate({ title, cost: Number(cost) }, { onSuccess: () => setTitle("") });
  };

  return (
    <section aria-label="Rewards" className="flex flex-col gap-3">
      <p className="flex items-center gap-2 font-semibold">
        <Gift className="size-4 text-primary" />
        {plural(balance, "point")} to spend
      </p>
      <ul className="grid grid-cols-2 gap-3 empty:hidden">
        {rewards.map((reward) => (
          <li
            key={reward.id}
            className={cn("tile flex items-center gap-3 p-4", reward.claimed_at && "opacity-60")}
          >
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="truncate font-semibold">{reward.title}</span>
              <span className="text-muted text-xs tabular-nums">{reward.cost} XP</span>
            </span>
            {reward.claimed_at ? (
              <Chip icon={Check} value="Claimed" label="Claimed" />
            ) : (
              <>
                <Button
                  className="rounded-full"
                  disabled={balance < reward.cost || claim.isPending}
                  onClick={() => claim.mutate(reward.id)}
                >
                  Claim
                </Button>
                <IconButton
                  variant="ghost"
                  label={`Remove ${reward.title}`}
                  onClick={() => remove.mutate(reward.id)}
                >
                  <X />
                </IconButton>
              </>
            )}
          </li>
        ))}
      </ul>
      <form onSubmit={submit} className="flex gap-2">
        <Input
          aria-label="Reward"
          placeholder="A new keyboard"
          className="min-w-0 flex-1"
          value={title}
          maxLength={120}
          onChange={(event) => setTitle(event.target.value)}
        />
        <Input
          aria-label="Price in XP"
          type="number"
          min={1}
          className="w-28"
          value={cost}
          onChange={(event) => setCost(event.target.value)}
        />
        <Button type="submit" disabled={!title.trim() || !Number(cost) || add.isPending}>
          Add
        </Button>
      </form>
      <ErrorNote error={add.error ?? claim.error ?? remove.error} />
    </section>
  );
}
