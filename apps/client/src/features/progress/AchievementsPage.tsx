import type { Progression, Reward } from "@momentum/shared-types";
import { Button, cn, Input } from "@momentum/ui";
import { Award, Lock } from "lucide-react";
import { type FormEvent, useState } from "react";
import { ErrorNote } from "../../components";
import { api, dataFrom } from "../../lib/api";
import { idempotent } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { formatDay, plural } from "../journeys/format";
import { MomentumLine } from "../journeys/MomentumLine";
import { Celebration } from "./Celebration";
import { useProgression, useRewardChange } from "./queries";

export function AchievementsPage() {
  const progression = useProgression();
  return (
    <>
      <h1 className="mb-6 font-semibold text-xl">Achievements</h1>
      <Celebration />
      <Loading query={progression} />
      {progression.data && <Overview data={progression.data} />}
    </>
  );
}

function Overview({ data }: { data: Progression }) {
  const percent = Math.floor((data.xp_into_level * 100) / data.xp_for_level);
  return (
    <div className="flex flex-col gap-8">
      <section aria-label="Level" className="flex flex-col gap-2">
        <p className="tabular-nums">
          <span className="font-semibold text-2xl">Level {data.level}</span>{" "}
          <span className="text-muted">
            {data.xp} XP
            {data.today_xp > 0 && ` · +${data.today_xp} today`}
          </span>
        </p>
        <MomentumLine label="Progress to the next level" percent={percent} />
        <p className="text-muted text-xs tabular-nums">
          {data.xp_for_level - data.xp_into_level} XP to level {data.level + 1}
        </p>
      </section>

      <section aria-labelledby="badges">
        <h2 id="badges" className="mb-2 font-semibold">
          Badges
        </h2>
        <ul className="grid grid-cols-2 gap-2">
          {data.achievements.map((item) => {
            const earned = item.current >= item.target;
            const Icon = earned ? Award : Lock;
            return (
              <li
                key={item.code}
                className={cn(
                  "flex gap-3 rounded-card border border-border p-3",
                  !earned && "text-muted",
                )}
              >
                <Icon aria-hidden className={cn("size-5 shrink-0", earned && "text-primary")} />
                <div className="min-w-0">
                  <p className="font-semibold">{item.title}</p>
                  <p className="text-muted text-xs">{item.description}</p>
                  <p className="text-muted text-xs tabular-nums">
                    {earned ? "Earned" : `${item.current} of ${item.target}`}
                  </p>
                </div>
              </li>
            );
          })}
        </ul>
      </section>

      <Rewards rewards={data.rewards} balance={data.balance} />

      {data.records.length > 0 && (
        <section aria-labelledby="records">
          <h2 id="records" className="mb-2 font-semibold">
            Personal records
          </h2>
          <dl className="divide-y divide-border">
            {data.records.map((record) => (
              <div key={record.label} className="flex justify-between gap-4 py-2">
                <dt>
                  {record.label}
                  {record.detail && (
                    <span className="block text-muted text-xs">{record.detail}</span>
                  )}
                </dt>
                <dd className="tabular-nums">{record.value}</dd>
              </div>
            ))}
          </dl>
        </section>
      )}

      {data.history.length > 0 && (
        <section aria-labelledby="history">
          <h2 id="history" className="mb-2 font-semibold">
            Points history
          </h2>
          <ul className="divide-y divide-border">
            {data.history.map((row) => (
              <li key={row.id} className="flex justify-between gap-4 py-1.5">
                <span className="min-w-0 truncate">
                  {row.title}{" "}
                  <span className="text-muted text-xs">{formatDay(row.local_date)}</span>
                </span>
                <span className={cn("tabular-nums", row.amount < 0 && "text-muted")}>
                  {row.amount > 0 ? `+${row.amount}` : row.amount}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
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
    <section aria-labelledby="rewards" className="flex flex-col gap-2">
      <h2 id="rewards" className="font-semibold">
        Your rewards
      </h2>
      <p className="text-muted">
        Promise yourself something and give it a price. You have {plural(balance, "point")} to
        spend.
      </p>
      <ul className="divide-y divide-border">
        {rewards.map((reward) => (
          <li key={reward.id} className="flex items-center gap-3 py-2">
            <span className={cn("min-w-0 flex-1", reward.claimed_at && "text-muted")}>
              {reward.title}
            </span>
            <span className="text-muted tabular-nums">{reward.cost} XP</span>
            {reward.claimed_at ? (
              <span className="text-muted">Claimed</span>
            ) : (
              <>
                <Button
                  disabled={balance < reward.cost || claim.isPending}
                  onClick={() => claim.mutate(reward.id)}
                >
                  Claim
                </Button>
                <Button variant="ghost" onClick={() => remove.mutate(reward.id)}>
                  Remove
                </Button>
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
