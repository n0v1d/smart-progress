import type { Freezes, Progression, ShopItem } from "@momentum/shared-types";
import { Button, cn } from "@momentum/ui";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { CalendarPlus, CalendarRange, Coins, Shield, ShieldCheck, Zap } from "lucide-react";
import { useState } from "react";
import { ErrorNote } from "../../components";
import { api, ensureOk } from "../../lib/api";
import { idempotent, useOperationKey } from "../../lib/operation";
import { Loading } from "../daily/Loading";
import { plural } from "../journeys/format";
import { Chip } from "../ui/bits";
import { Ring } from "../ui/Ring";
import { useProgression } from "./queries";

const ICONS: Record<string, typeof Shield> = {
  streak_freeze: Shield,
  day_freeze: ShieldCheck,
  longer_break: CalendarRange,
  extra_break: CalendarPlus,
};

export function ShopPage() {
  const progression = useProgression();
  return (
    <>
      <h1 className="sr-only">Shop</h1>
      <Loading query={progression} />
      {progression.data && <Shop data={progression.data} />}
    </>
  );
}

function Shop({ data }: { data: Progression }) {
  return (
    <div className="flex flex-col gap-6">
      <section aria-label="Balance" className="tile rise flex items-center gap-4 p-5">
        <span className="grid size-14 place-items-center rounded-full bg-sunken text-primary">
          <Coins className="size-7" />
        </span>
        <p className="flex-1">
          <span className="block font-semibold text-3xl tabular-nums">{data.balance}</span>
          <span className="text-muted text-xs">XP to spend</span>
        </p>
        <Ring
          label="XP earned today"
          percent={Math.floor((data.today_xp * 100) / data.daily_limit)}
          size={64}
          stroke={6}
        >
          <Zap aria-hidden className="size-5 text-primary" />
        </Ring>
        <p className="text-muted text-xs tabular-nums">
          <span className="block font-semibold text-base text-text">
            {data.today_xp} / {data.daily_limit}
          </span>
          today, at most
        </p>
      </section>

      <Medals freezes={data.freezes} />

      <section aria-label="Items">
        <h2 className="mb-3 font-semibold">Power-ups</h2>
        <ul className="grid grid-cols-2 gap-3">
          {data.shop.map((item) => (
            <Item key={item.code} item={item} balance={data.balance} />
          ))}
        </ul>
      </section>
    </div>
  );
}

/** Freezes held, and how close the next one is to being earned. */
function Medals({ freezes }: { freezes: Freezes }) {
  const medals = [
    {
      key: "day",
      name: "Whole day",
      held: freezes.day,
      toward: freezes.toward_day,
      every: freezes.day_every,
      icon: ShieldCheck,
    },
    ...freezes.journeys.map((journey) => ({
      key: journey.journey_id,
      name: journey.name,
      held: journey.held,
      toward: journey.toward,
      every: freezes.streak_every,
      icon: Shield,
    })),
  ];
  return (
    <section aria-label="Freeze medals">
      <h2 className="mb-1 font-semibold">Freeze medals</h2>
      <p className="mb-3 text-muted text-xs">
        Earned by showing up in a row, and used for you on a missed day.
      </p>
      <ul className="grid grid-cols-3 gap-3 lg:grid-cols-4">
        {medals.map(({ key, name, held, toward, every, icon: Icon }) => (
          <li key={key} className="tile lift flex flex-col items-center gap-2 p-4 text-center">
            <Ring
              label={`${name}: days toward the next freeze`}
              percent={Math.floor((toward * 100) / every)}
              size={60}
              stroke={5}
            >
              <Icon
                aria-hidden
                className={cn("size-6", held > 0 ? "text-primary" : "text-muted")}
              />
            </Ring>
            <p className="w-full truncate font-semibold">{name}</p>
            <p className="text-muted text-xs tabular-nums">
              {plural(held, "freeze")} · {toward}/{every} days
            </p>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Item({ item, balance }: { item: ShopItem; balance: number }) {
  const client = useQueryClient();
  const operation = useOperationKey();
  const [asking, setAsking] = useState(false);
  const buy = useMutation({
    mutationFn: () => {
      const body = { item: item.code };
      return ensureOk(
        api.POST("/api/v1/purchases", {
          params: { header: idempotent(operation.keyFor(body)) },
          body,
        }),
      );
    },
    onSuccess: () => {
      operation.done();
      setAsking(false);
      // Freezes and days off change with what is held.
      return client.invalidateQueries({ queryKey: ["user"] });
    },
    networkMode: "always",
  });
  const Icon = ICONS[item.code] ?? Shield;
  const short = item.price - balance;

  return (
    <li className="tile lift flex flex-col gap-3 p-4">
      <div className="flex items-center gap-3">
        <span className="grid size-12 shrink-0 place-items-center rounded-full bg-sunken text-primary">
          <Icon aria-hidden className="size-6" />
        </span>
        <span className="min-w-0 flex-1 font-semibold">{item.title}</span>
        {item.held > 0 && <Chip icon={Icon} value={item.held} label={`${item.held} held`} />}
      </div>
      <p className="flex-1 text-muted text-xs">{item.description}</p>
      {asking ? (
        <div className="flex gap-2">
          <Button className="flex-1" disabled={buy.isPending} onClick={() => buy.mutate()}>
            Spend {item.price} XP
          </Button>
          <Button variant="secondary" onClick={() => setAsking(false)}>
            Cancel
          </Button>
        </div>
      ) : (
        <Button
          variant={short > 0 ? "secondary" : "primary"}
          disabled={short > 0}
          title={short > 0 ? `${short} XP short` : undefined}
          aria-label={`Buy ${item.title} for ${item.price} XP`}
          onClick={() => setAsking(true)}
        >
          <Coins />
          {item.price} XP
        </Button>
      )}
      <ErrorNote error={buy.error} />
    </li>
  );
}
