import type { User } from "@momentum/shared-types";
import { cn } from "@momentum/ui";
import {
  BookOpen,
  ChartColumn,
  Inbox,
  Lightbulb,
  type LucideIcon,
  Search,
  Settings,
  Sun,
  Target,
  Timer,
} from "lucide-react";
import { type ReactNode, useCallback, useState } from "react";
import { MemoryRouter, Navigate, NavLink, Route, Routes } from "react-router";
import type { ServerConfig } from "../../lib/native";
import { ServerStatus } from "../connection/ServerStatus";
import { DashboardPage } from "../daily/DashboardPage";
import { TodayPage } from "../daily/TodayPage";
import { FocusPage } from "../focus/FocusPage";
import { TimerSync } from "../focus/TimerSync";
import { IdeasPage, StartIdeaPage } from "../ideas/IdeasPage";
import { InboxPage } from "../inbox/InboxPage";
import { useInbox } from "../inbox/queries";
import { ReminderSettings } from "../inbox/ReminderSettings";
import { JournalPage } from "../journal/JournalPage";
import { EditJourneyPage, JourneyPage, NewJourneyPage } from "../journeys/JourneyPage";
import { JourneysPage } from "../journeys/JourneysPage";
import { AchievementsPage } from "../progress/AchievementsPage";
import { Celebration } from "../progress/Celebration";
import { ShopPage } from "../progress/ShopPage";
import { ReportsPage } from "../reports/ReportsPage";
import { AccountPage } from "../settings/AccountPage";
import { DevicesPage } from "../settings/DevicesPage";
import { PreferencesEditor } from "../settings/PreferencesEditor";
import { ThisComputer } from "../settings/ThisComputer";
import { SyncBadge } from "../sync/SyncBadge";
import { TimelinePage } from "../timeline/TimelinePage";
import { CommandPalette, Shortcuts } from "./CommandPalette";
import { Sections } from "./Sections";

interface Props {
  user: User;
  config: ServerConfig;
  onUser: (user: User) => void;
  onSignedOut: () => void;
  onDisconnected: () => void;
}

/** A section appears here only once the feature behind it works. */
const SECTIONS = [
  { path: "/today", label: "Today", icon: Sun },
  { path: "/journeys", label: "Journeys", icon: Target },
  { path: "/focus", label: "Focus", icon: Timer },
  { path: "/journal", label: "Journal", icon: BookOpen },
  { path: "/insights", label: "Insights", icon: ChartColumn },
  { path: "/ideas", label: "Ideas", icon: Lightbulb },
];

const PATHS = SECTIONS.map((section) => section.path);

const RAIL =
  "group relative grid size-11 cursor-default place-items-center rounded-control transition focus-visible:outline-2 focus-visible:outline-primary active:scale-95";

/* The name shows beside the icon under the pointer, and is what is read aloud. */
function Tip({ children }: { children: ReactNode }) {
  return (
    <span className="pointer-events-none absolute left-full z-30 ml-3 whitespace-nowrap rounded-control bg-text px-2 py-1 font-medium text-bg text-xs opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100">
      {children}
    </span>
  );
}

function Item({
  path,
  label,
  icon: Icon,
  children,
}: {
  path: string;
  label: string;
  icon: LucideIcon;
  children?: ReactNode;
}) {
  return (
    <NavLink
      to={path}
      className={({ isActive }) =>
        cn(
          RAIL,
          isActive ? "bg-primary text-on-primary" : "text-muted hover:bg-surface hover:text-text",
        )
      }
    >
      <Icon className="size-5" />
      <Tip>{label}</Tip>
      {children}
    </NavLink>
  );
}

export function AppShell({ user, config, onUser, onSignedOut, onDisconnected }: Props) {
  const [searching, setSearching] = useState(false);
  const toggleSearch = useCallback(() => setSearching((open) => !open), []);
  const insights = [
    { path: "/insights", label: "Overview" },
    { path: "/insights/analytics", label: "Analytics" },
    { path: "/insights/timeline", label: "Timeline" },
    ...(user.gamification
      ? [
          { path: "/insights/shop", label: "Shop" },
          { path: "/insights/achievements", label: "Achievements" },
        ]
      : []),
  ];
  const settings = [
    { path: "/settings", label: "Preferences" },
    { path: "/settings/computer", label: "This computer" },
    { path: "/settings/account", label: "Account" },
    { path: "/settings/devices", label: "Devices" },
    { path: "/settings/server", label: "Server" },
  ];

  return (
    <MemoryRouter>
      <Shortcuts paths={PATHS} onSearch={toggleSearch} />
      <div className="flex h-screen">
        {/* The space at the top holds the window buttons on macOS. */}
        <nav
          aria-label="Main"
          data-tauri-drag-region
          className="flex w-19 shrink-0 flex-col items-center gap-1 border-border border-r bg-sunken px-3 pt-(--titlebar) pb-3"
        >
          {SECTIONS.map((section) => (
            <Item key={section.path} {...section} />
          ))}
          <TimerSync />
          <div className="mt-auto flex flex-col items-center gap-1">
            <button
              type="button"
              onClick={() => setSearching(true)}
              className={cn(RAIL, "text-muted hover:bg-surface hover:text-text")}
            >
              <Search className="size-5" />
              <Tip>Search (⌘K)</Tip>
            </button>
            <Item path="/inbox" label="Inbox" icon={Inbox}>
              <Unread />
            </Item>
            <Item path="/settings" label="Settings" icon={Settings} />
            <SyncBadge />
          </div>
        </nav>

        <main className="min-w-0 flex-1 overflow-y-auto px-8 pt-(--titlebar) pb-10">
          <div className="mx-auto max-w-4xl">
            <Routes>
              <Route path="/" element={<Navigate to="/today" replace />} />
              <Route
                path="/today"
                element={
                  <>
                    {user.gamification && <Celebration />}
                    <TodayPage shop={user.gamification} />
                  </>
                }
              />
              <Route path="/journeys" element={<JourneysPage />} />
              <Route path="/focus" element={<FocusPage />} />
              <Route path="/journal" element={<JournalPage />} />
              <Route path="/ideas" element={<IdeasPage />} />
              <Route path="/inbox" element={<InboxPage />} />
              <Route path="/insights" element={<Sections label="Insights" items={insights} />}>
                <Route index element={<DashboardPage user={user} />} />
                <Route path="analytics" element={<ReportsPage />} />
                <Route path="timeline" element={<TimelinePage />} />
                <Route path="achievements" element={<AchievementsPage />} />
                <Route path="shop" element={<ShopPage />} />
              </Route>
              <Route path="/ideas/:id/start" element={<StartIdeaPage user={user} />} />
              <Route path="/journeys/new" element={<NewJourneyPage user={user} />} />
              <Route path="/journeys/:id" element={<JourneyPage user={user} />} />
              <Route path="/journeys/:id/edit" element={<EditJourneyPage user={user} />} />
              <Route path="/settings" element={<Sections label="Settings" items={settings} />}>
                <Route
                  index
                  element={
                    <Page title="Preferences">
                      <PreferencesEditor user={user} submitLabel="Save" onSaved={onUser} />
                      <ReminderSettings />
                    </Page>
                  }
                />
                <Route
                  path="computer"
                  element={
                    <Page title="This computer">
                      <ThisComputer />
                    </Page>
                  }
                />
                <Route
                  path="account"
                  element={
                    <Page title="Account">
                      <AccountPage user={user} onSaved={onUser} onSignedOut={onSignedOut} />
                    </Page>
                  }
                />
                <Route
                  path="devices"
                  element={
                    <Page title="Devices">
                      <DevicesPage onSignedOut={onSignedOut} />
                    </Page>
                  }
                />
                <Route
                  path="server"
                  element={
                    <Page title="Server">
                      <ServerStatus config={config} onDisconnected={onDisconnected} />
                    </Page>
                  }
                />
              </Route>
            </Routes>
          </div>
        </main>
      </div>
      {searching && <CommandPalette onClose={() => setSearching(false)} />}
    </MemoryRouter>
  );
}

function Unread() {
  const unread = useInbox().data?.unread ?? 0;
  if (unread === 0) return null;
  return (
    <span className="pop absolute top-0.5 right-0.5 grid min-w-4 place-items-center rounded-full bg-danger px-1 text-[10px] text-white leading-4">
      {unread}
    </span>
  );
}

function Page({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="max-w-2xl">
      <h1 className="mb-6 font-semibold text-2xl">{title}</h1>
      {children}
    </div>
  );
}
