import type { Dashboard, User } from "@momentum/shared-types";
import { useState } from "react";
import { Link } from "react-router";
import { useFocusList } from "../focus/queries";
import { accentStyle } from "../journeys/catalog";
import { formatDay, formatMinutes, formatProgress, plural } from "../journeys/format";
import { MomentumLine } from "../journeys/MomentumLine";
import { useProgression } from "../progress/queries";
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
      <h1 className="font-semibold text-xl">
        {hello}, {user.display_name}
      </h1>
      {dashboard.data && <p className="mb-6 text-muted">{formatDay(dashboard.data.date)}</p>}
      {user.gamification && <LevelLine />}
      <Loading query={dashboard} />
      {dashboard.data && <Overview data={dashboard.data} weekStart={user.week_start} />}
    </>
  );
}

function LevelLine() {
  const { data } = useProgression();
  if (!data) return null;
  return (
    <p className="mb-6 text-muted tabular-nums">
      <Link to="/achievements" className="text-primary underline">
        Level {data.level}
      </Link>{" "}
      · {data.xp_for_level - data.xp_into_level} XP to the next
      {data.today_xp > 0 && ` · +${data.today_xp} today`}
    </p>
  );
}

function Overview({ data, weekStart }: { data: Dashboard; weekStart: number }) {
  const current = data.continue_journey;
  const { week } = data;
  const streaks = [
    { label: "Day streak", streak: data.global_streak, hint: "Days with a minimum met" },
    { label: "Perfect days", streak: data.perfect_streak, hint: "Every target met" },
    { label: "Consistent weeks", streak: data.weekly_streak, hint: "80% of the plan or more" },
  ];

  return (
    <div className="flex flex-col gap-8">
      <section aria-label="Today" className="flex flex-col gap-2">
        <p className="tabular-nums">
          {data.planned > 0 ? (
            <>
              <span className="font-semibold text-2xl">{data.completion_full ?? 0}%</span>{" "}
              <span className="text-muted">
                of today's plan · {data.met_min} of {data.planned} minimums met
              </span>
            </>
          ) : (
            <span className="text-muted">Nothing is planned for today.</span>
          )}
        </p>
        {data.planned > 0 && <MomentumLine label="Today" percent={data.completion_full ?? 0} />}
        <Link to="/today" className="self-start text-primary underline">
          Open today's plan
        </Link>
      </section>

      <section aria-label="Streaks">
        <dl className="grid grid-cols-3 gap-4">
          {streaks.map(({ label, streak, hint }) => (
            <div key={label}>
              <dt className="text-muted text-xs">{label}</dt>
              <dd className="font-semibold text-2xl tabular-nums">{streak.current}</dd>
              <dd className="text-muted text-xs">
                Best {streak.best} · {hint}
              </dd>
            </div>
          ))}
        </dl>
        <p className="mt-2 text-muted text-xs">
          {plural(data.freezes_left, "streak freeze")} left this month.
        </p>
      </section>

      {current && (
        <section
          aria-label="Continue where you left off"
          className="rounded-card border border-border bg-surface p-4"
          style={accentStyle(current.accent)}
        >
          <h2 className="text-muted text-xs">Continue where you left off</h2>
          <Link
            to={`/journeys/${current.id}`}
            className="rounded-control font-semibold focus-visible:outline-2 focus-visible:outline-primary"
          >
            {current.name}
          </Link>
          <p className="text-muted tabular-nums">{formatProgress(current.metric)}</p>
          {(current.next_action || current.next_task) && (
            <p>Next: {current.next_action || current.next_task?.title}</p>
          )}
          {current.motivation && (
            <p className="mt-2 select-text text-muted">Why you started: {current.motivation}</p>
          )}
        </section>
      )}

      {data.next_actions.length > 0 && (
        <Section title="Next actions">
          <JourneyList
            items={data.next_actions.map(({ id, name, step }) => ({ id, name, note: step }))}
          />
        </Section>
      )}

      {data.nearly_done.length > 0 && (
        <Section title="Nearly there">
          <JourneyList items={data.nearly_done} />
        </Section>
      )}

      <FocusToday />

      <Section title="This week">
        <p className="tabular-nums">
          {week.planned > 0 && `${week.met} of ${week.planned} planned sessions met · `}
          {week.entries === 1 ? "1 entry" : `${week.entries} entries`}
          {Number(week.minutes) > 0 && ` · ${formatMinutes(Number(week.minutes))}`}
        </p>
      </Section>

      {data.deadlines.length > 0 && (
        <Section title="Deadlines">
          <JourneyList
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
      {data.neglected.length > 0 && (
        <Section title="Waiting for you">
          <JourneyList items={data.neglected} />
        </Section>
      )}
      {data.completed.length > 0 && (
        <Section title="Recently completed">
          <JourneyList items={data.completed} />
        </Section>
      )}

      <Section title="Activity">
        <Heatmap weekStart={weekStart} />
      </Section>
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section aria-label={title}>
      <h2 className="mb-2 font-semibold text-[15px]">{title}</h2>
      {children}
    </section>
  );
}

function JourneyList({ items }: { items: { id: string; name: string; note?: string }[] }) {
  return (
    <ul className="flex flex-col gap-1">
      {items.map((item) => (
        <li key={item.id} className="flex justify-between gap-3">
          <Link
            to={`/journeys/${item.id}`}
            className="truncate rounded-control focus-visible:outline-2 focus-visible:outline-primary"
          >
            {item.name}
          </Link>
          {item.note && <span className="shrink-0 text-muted">{item.note}</span>}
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
      <p>
        {formatMinutes(Math.floor((focus.data?.today_s ?? 0) / 60))} today · {formatMinutes(total)}{" "}
        in all
      </p>
    </Section>
  );
}
