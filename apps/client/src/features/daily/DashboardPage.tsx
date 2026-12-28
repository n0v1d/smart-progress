import type { Dashboard, User } from "@momentum/shared-types";
import {
  CalendarCheck,
  CalendarClock,
  Check,
  Flame,
  Hourglass,
  type LucideIcon,
  Snowflake,
  Sparkles,
  Star,
  Timer,
  Trophy,
  Zap,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import { useFocusList } from "../focus/queries";
import { accentStyle } from "../journeys/catalog";
import { formatMinutes, formatProgress, plural } from "../journeys/format";
import { useProgression } from "../progress/queries";
import { Chip } from "../ui/bits";
import { Ring } from "../ui/Ring";
import { Heatmap } from "./Heatmap";
import { Loading } from "./Loading";
import { useDashboard } from "./queries";

function greeting(hour: number) {
  if (hour < 5) return "Still up";
  if (hour < 12) return "Good morning";
  return hour < 17 ? "Good afternoon" : "Good evening";
}

export function DashboardPage({ user }: { user: User }) {
  const dashboard = useDashboard();
  const [hello] = useState(() => greeting(new Date().getHours()));
  return (
    <>
      <h1 className="mb-5 font-semibold text-2xl">
        {hello}, {user.display_name}
      </h1>
      <Loading query={dashboard} />
      {dashboard.data && <Overview data={dashboard.data} user={user} />}
    </>
  );
}

function Level() {
  const { data } = useProgression();
  if (!data) return null;
  const percent = Math.floor((data.xp_into_level * 100) / data.xp_for_level);
  return (
    <Link
      to="/insights/achievements"
      className="tile lift flex cursor-default items-center gap-3 p-4 focus-visible:outline-2 focus-visible:outline-primary"
    >
      <Ring label="Progress to the next level" percent={percent}>
        <span className="font-semibold tabular-nums">{data.level}</span>
      </Ring>
      <span className="flex flex-col">
        <span className="font-semibold">Level {data.level}</span>
        <span className="text-muted text-xs tabular-nums">
          {data.xp_for_level - data.xp_into_level} XP to go
        </span>
      </span>
      {data.today_xp > 0 && (
        <Chip icon={Zap} value={`+${data.today_xp}`} label={`${data.today_xp} XP today`} />
      )}
    </Link>
  );
}

function Stat({
  icon: Icon,
  value,
  label,
  hint,
}: {
  icon: LucideIcon;
  value: ReactNode;
  label: string;
  hint?: string;
}) {
  return (
    <div title={hint} className="tile lift flex flex-col items-center gap-1 p-4 text-center">
      <Icon aria-hidden className="size-5 text-primary" />
      <dd className="font-semibold text-2xl tabular-nums">{value}</dd>
      <dt className="text-muted text-xs">{label}</dt>
    </div>
  );
}

function Overview({ data, user }: { data: Dashboard; user: User }) {
  const current = data.continue_journey;
  const { week } = data;
  const streaks = [
    { label: "Day streak", icon: Flame, streak: data.global_streak, hint: "Minimum met" },
    { label: "Perfect days", icon: Star, streak: data.perfect_streak, hint: "Every target met" },
    {
      label: "Good weeks",
      icon: CalendarCheck,
      streak: data.weekly_streak,
      hint: "80% of the plan or more",
    },
  ];

  return (
    <div className="rise flex flex-col gap-6">
      <div className="grid grid-cols-2 gap-3">
        <section aria-label="Today">
          <Link
            to="/today"
            className="tile lift flex cursor-default items-center gap-3 p-4 focus-visible:outline-2 focus-visible:outline-primary"
          >
            <Ring label="Today" percent={data.completion_full ?? 0}>
              <span className="font-semibold text-xs tabular-nums">
                {data.completion_full ?? 0}%
              </span>
            </Ring>
            <span className="flex flex-col">
              <span className="font-semibold">Today's plan</span>
              <span className="text-muted text-xs tabular-nums">
                {data.planned > 0
                  ? `${data.met_min} of ${data.planned} minimums`
                  : "Nothing planned"}
              </span>
            </span>
          </Link>
        </section>
        {user.gamification && <Level />}
      </div>

      <section aria-label="Streaks" className="flex flex-col items-center gap-2">
        <dl className="grid w-full grid-cols-3 gap-3">
          {streaks.map(({ label, icon, streak, hint }) => (
            <Stat
              key={label}
              icon={icon}
              value={streak.current}
              label={label}
              hint={`${hint} · best ${streak.best}`}
            />
          ))}
        </dl>
        <Chip
          icon={Snowflake}
          value={data.day_freezes}
          label={`${plural(data.day_freezes, "day freeze")} held. ${data.toward_day_freeze} of 10 days toward the next.`}
        />
      </section>

      <Section title="This week">
        <dl className="grid grid-cols-3 gap-3">
          <Stat icon={Check} value={`${week.met}/${week.planned}`} label="Sessions met" />
          <Stat icon={Sparkles} value={week.entries} label="Entries" />
          <Stat icon={Timer} value={formatMinutes(Number(week.minutes))} label="Time" />
        </dl>
      </Section>

      {current && (
        <section aria-label="Continue where you left off" style={accentStyle(current.accent)}>
          <Link
            to={`/journeys/${current.id}`}
            title={current.motivation || undefined}
            className="tile lift flex cursor-default items-center gap-4 border-l-(--accent) border-l-4 p-4 focus-visible:outline-2 focus-visible:outline-primary"
          >
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="text-muted text-xs">Continue</span>
              <span className="truncate font-semibold">{current.name}</span>
              <span className="truncate text-muted text-xs">
                {current.next_action || current.next_task?.title}
              </span>
            </span>
            <span className="shrink-0 tabular-nums">{formatProgress(current.metric)}</span>
          </Link>
        </section>
      )}

      <FocusToday />

      {data.next_actions.length > 0 && (
        <Section title="Next actions">
          <JourneyList
            items={data.next_actions.map(({ id, name, step }) => ({ id, name, note: step }))}
          />
        </Section>
      )}
      {data.deadlines.length > 0 && (
        <Section title="Deadlines">
          <JourneyList
            icon={CalendarClock}
            items={data.deadlines.map((d) => ({
              ...d,
              note:
                d.days_left < 0
                  ? `${plural(-d.days_left, "day")} overdue`
                  : d.days_left === 0
                    ? "Due today"
                    : `${plural(d.days_left, "day")} left`,
            }))}
          />
        </Section>
      )}
      {data.nearly_done.length > 0 && (
        <Section title="Nearly there">
          <JourneyList icon={Sparkles} items={data.nearly_done} />
        </Section>
      )}
      {data.neglected.length > 0 && (
        <Section title="Waiting for you">
          <JourneyList icon={Hourglass} items={data.neglected} />
        </Section>
      )}
      {data.completed.length > 0 && (
        <Section title="Completed">
          <JourneyList icon={Trophy} items={data.completed} />
        </Section>
      )}

      <Section title="Activity">
        <div className="tile p-4">
          <Heatmap weekStart={user.week_start} />
        </div>
      </Section>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title}>
      <h2 className="mb-2 font-semibold text-muted text-xs uppercase tracking-wide">{title}</h2>
      {children}
    </section>
  );
}

function JourneyList({
  items,
  icon: Icon,
}: {
  items: { id: string; name: string; note?: string }[];
  icon?: LucideIcon;
}) {
  return (
    <ul className="flex flex-wrap gap-2">
      {items.map((item) => (
        <li key={item.id}>
          <Link
            to={`/journeys/${item.id}`}
            className="tile lift flex max-w-xs cursor-default items-center gap-2 px-3 py-2 focus-visible:outline-2 focus-visible:outline-primary"
          >
            {Icon && <Icon aria-hidden className="size-4 shrink-0 text-primary" />}
            <span className="truncate font-medium">{item.name}</span>
            {item.note && <span className="truncate text-muted text-xs">{item.note}</span>}
          </Link>
        </li>
      ))}
    </ul>
  );
}

/** Time on the focus timer, once there is some. */
function FocusToday() {
  const focus = useFocusList();
  const total = Math.floor((focus.data?.total_s ?? 0) / 60);
  if (!(total > 0)) return null;
  return (
    <Section title="Focus">
      <Chip
        icon={Timer}
        value={`${formatMinutes(Math.floor((focus.data?.today_s ?? 0) / 60))} today · ${formatMinutes(total)} in all`}
        label="Focus time"
      />
    </Section>
  );
}
