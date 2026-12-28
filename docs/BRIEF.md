# smart-progress


Act as a senior software architect, Rust engineer, cross-platform
application developer, backend engineer, product designer and
DevOps engineer.

I want to build a production-quality, self-hostable, cross-platform
personal productivity, learning, habit and project progression
application called Momentum.

The application should help me develop discipline, maintain
consistency, finish projects, complete courses and track my
personal growth.

I am a third-year B.Tech Computer Science student.

I own a MacBook Air M3, Windows laptop, iPhone, iPad and a
personal Linux homelab running Docker.

I already have a domain, nullcore.in, along with Cloudflare
Tunnel and Nginx reverse proxy infrastructure.

The entire application must be designed around this environment.

==================================================
1. NON-NEGOTIABLE ARCHITECTURE
==================================================

Build the application using a shared cross-platform codebase.

Initial target platforms:

- macOS Apple Silicon
- macOS Intel where practical
- Windows 10 and Windows 11

Future target platforms:

- iOS
- Android
- iPadOS
- Web browser
- ESP32 hardware integrations

The first release must be an actual installable desktop
application for macOS and Windows.

Do not make the primary application a browser-only website
or PWA.

Use Tauri v2 with Rust and React.

Maximise shared code between all platforms.

Avoid maintaining separate application implementations for
Windows and macOS.

Platform-specific code should be isolated behind small,
well-defined adapters.

The application must connect to a remote central backend
hosted on my personal homelab.

The central backend must run independently of the desktop
application.

All devices must access the same backend and user account.

The backend URL must be configurable.

Example:

https://momentum.nullcore.in

Do not hardcode the production domain.

Allow the user to configure the server address during
initial onboarding and later through settings.

==================================================
2. REQUIRED TECHNOLOGY STACK
==================================================

CLIENT APPLICATION:

- Tauri v2
- Rust
- React
- TypeScript strict mode
- Vite
- Tailwind CSS
- shadcn/ui
- Lucide React icons
- TanStack Query
- Zustand where appropriate
- React Hook Form
- Zod
- Recharts or an equivalent chart library
- Motion for subtle animations
- SQLite for local caching and offline operations

CENTRAL BACKEND:

- Rust
- Axum
- Tokio
- PostgreSQL
- SQLx
- REST API
- WebSocket support where useful
- OpenAPI documentation
- Structured logging
- Background workers
- Database migrations

INFRASTRUCTURE:

- Docker
- Docker Compose
- Linux server deployment
- Nginx reverse proxy compatibility
- Cloudflare Tunnel compatibility
- Persistent volumes
- Configurable environment variables
- Automated database backup scripts

Use stable, maintained and mutually compatible dependencies.

Avoid unnecessary infrastructure and mandatory paid services.

Do not introduce Redis, Kubernetes or microservices unless
there is a demonstrated technical requirement.

==================================================
3. BACKEND AND HOMELAB DEPLOYMENT
==================================================

The backend must be completely self-hostable.

I should be able to deploy the server using:

docker compose up -d

Provide a production-ready Docker Compose configuration
containing:

1. Rust API server.
2. PostgreSQL database.
3. Background worker if required.
4. Persistent storage volumes.

The backend should expose a configurable internal HTTP port.

Default port: 8080.

Nginx and Cloudflare Tunnel will already exist on my server.

Do not require replacing my existing reverse proxy setup.

Provide example Nginx configurations for:

- Nginx running directly on Linux.
- Nginx running inside Docker on a shared Docker network.
- WebSocket forwarding.
- File uploads.
- Correct proxy headers.

The intended external request path is:

Desktop Application
→ https://momentum.nullcore.in
→ Cloudflare Tunnel
→ Nginx
→ Rust API
→ PostgreSQL

PostgreSQL must not be publicly exposed.

Support HTTPS production connections.

Allow explicitly configured local development connections.

Provide:

- Dockerfile with multi-stage builds.
- docker-compose.yml.
- .env.example.
- Health endpoints.
- Database migrations.
- Backup scripts.
- Restore instructions.
- Upgrade instructions.
- Persistent file storage.
- Container restart policies.
- Server deployment documentation.
- Troubleshooting documentation.

All secrets must be configurable and excluded from Git.

Keep the backend reasonably lightweight for a personal homelab.

==================================================
4. SHARED CODEBASE
==================================================

Use a single monorepo.

Recommended structure:

momentum/
  apps/
    client/
      src/
      src-tauri/
    server/
      src/
      migrations/
      tests/
  packages/
    ui/
    api-client/
    shared-types/
  infrastructure/
    docker/
    nginx/
    scripts/
  docs/
  docker-compose.yml
  README.md
  .env.example

Keep shared UI components, API clients, validation schemas
and common functionality reusable.

Generate TypeScript API definitions from the backend OpenAPI
schema where practical.

Avoid duplicating business logic across Rust and TypeScript.

The backend is authoritative for:

- Progress calculations.
- Streak calculations.
- XP transactions.
- Achievements.
- User accounts.
- Historical records.
- Journey completion.
- Synchronisation.

Client-side calculations may provide immediate previews but
must reconcile with authoritative backend results.

Design the architecture so mobile support can be added in
the future without rewriting the backend or the entire UI.

==================================================
5. NATIVE DESKTOP EXPERIENCE
==================================================

The application should feel like a professionally designed
desktop application.

MACOS:

- Native macOS traffic-light window controls.
- Native application menu.
- macOS-appropriate title bar.
- Optional sidebar translucency where supported.
- Command-based keyboard shortcuts.
- Native system notifications.
- Menu bar integration.
- Dock integration.
- Proper fullscreen support.
- Native file selection dialogs.
- macOS system fonts where appropriate.
- Correct behaviour when closing and reopening windows.
- Support system light and dark appearance.

WINDOWS:

- Native window controls.
- Windows-appropriate title bar.
- System tray integration.
- Control-based keyboard shortcuts.
- Native notifications.
- Proper maximise and minimise behaviour.
- Windows snapping compatibility.
- Native file selection dialogs.
- Windows system fonts where appropriate.
- Light and dark appearance support.

SHARED FEATURES:

- Single-instance application where supported.
- Remember window size and position.
- Optional launch at startup.
- Configurable minimise to tray.
- Native desktop notifications.
- Deep-link architecture.
- Global keyboard shortcuts where supported.
- Secure application update architecture.

Use platform-specific functionality only where required.

Do not create two separate frontend designs or duplicate
entire pages.

Use shared components with platform-aware design tokens,
spacing, typography and native integrations.

==================================================
6. SERVER CONNECTION AND AUTHENTICATION
==================================================

When the user opens the application for the first time,
show a beautiful onboarding screen.

Step 1:
Enter server URL.

Example:
https://momentum.nullcore.in

Step 2:
Test server connectivity and compatibility.

Step 3:
Login or initialise the first administrator account.

Step 4:
Configure timezone, working days, goals and appearance.

Step 5:
Create the first journey.

Authentication requirements:

- Secure password hashing using Argon2id.
- Short-lived access tokens.
- Rotating refresh tokens.
- Secure platform credential storage.
- Session revocation.
- Device management.
- Logout from individual devices.
- Optional logout from all devices.
- Authentication rate limiting.
- Support disabling public registration.
- Secure first-user bootstrap.
- Strict user data isolation.

Do not store passwords or long-lived authentication
credentials in plaintext localStorage.

Changing the configured server must require appropriate
confirmation and must isolate cached data between servers
and accounts.

==================================================
7. OFFLINE-FIRST EXPERIENCE
==================================================

The application should remain useful when:

- My homelab is temporarily offline.
- My internet connection is unavailable.
- I am travelling.
- The backend is restarting.

Use SQLite for supported local caching and offline activity.

Support:

- Viewing previously synchronised journeys.
- Logging progress offline.
- Completing cached tasks.
- Recording focus sessions.
- Creating journal entries.
- Persisting pending operations.
- Automatic synchronisation after reconnection.
- Manual retry.
- Visible synchronisation status.
- Safe conflict resolution.

Use unique operation identifiers and idempotent backend
requests to prevent duplicate progress and XP.

Distinguish incremental updates from absolute progress edits.

Avoid silently overwriting changes made on another device.

The central PostgreSQL database remains authoritative.

Clearly show states such as:

- Connected
- Offline
- Syncing
- All changes saved
- Pending changes
- Conflict detected

Implement online functionality first and introduce offline
synchronisation as a dedicated milestone.

==================================================
8. PRODUCT VISION
==================================================

I frequently start learning courses, reading books, building
projects and developing new skills but struggle to complete them.

I lose track of:

- How much progress I have made.
- Where I stopped.
- What I should do next.
- How consistently I worked.
- How much time I spent.
- Whether I am behind schedule.
- What I actually learned.

Build a product that encourages daily discipline through
visible progress, meaningful motivation, streaks and
gamification.

The application should immediately answer:

1. What should I do today?
2. How far have I come?
3. What exactly should I do next?

Logging progress should take less than five seconds.

==================================================
9. JOURNEYS
==================================================

Everything the user wants to complete is called a Journey.

Examples:

- Udemy video editing course.
- Learning Python.
- Completing 150 LeetCode questions.
- Reading Atomic Habits.
- Developing a smart home controller.
- Learning PCB design.
- Developing a mobile application.
- Completing a university subject.
- Exercising consistently.

Every journey contains:

- Name
- Description
- Icon
- Cover image
- Accent colour
- Category
- Priority
- Personal motivation
- Tracking method
- Measurement unit
- Starting progress
- Current progress
- Total target
- Start date
- Optional completion deadline
- Daily target
- Minimum daily target
- Weekly target
- Scheduled days
- Reminder settings
- Current streak
- Best streak
- Time invested
- Predicted completion date
- Learning resources
- External URLs
- Tasks
- Milestones
- Journal
- Next action
- Activity history

Supported statuses:

- Idea
- Planned
- Active
- Paused
- Completed
- Archived
- Discontinued

==================================================
10. FLEXIBLE PROGRESS TRACKING
==================================================

Implement the following tracking methods:

COUNT BASED:

A Udemy course contains 100 videos.
The user has completed 26 videos.

Display:
- 26% completed.
- 74 videos remaining.
- Today's target.
- Expected completion date.
- Quick +1 video button.

PAGE BASED:

A book contains 350 pages.
The current reading position is page 125.

Calculate remaining pages, average reading speed and
estimated completion.

TIME BASED:

Track learning goals such as 100 hours of programming.

Support manual time entry and integrated focus sessions.

TASK BASED:

Support tasks, subtasks, checklists, priorities,
dependencies and completion tracking.

WEIGHTED MILESTONES:

Example:

Research: 10% weight, 100% complete.
Hardware: 35% weight, 75% complete.
Software: 40% weight, 50% complete.
Enclosure: 15% weight, 0% complete.

Overall completion: 56.25%.

HABIT BASED:

Support recurring activities, daily completion,
weekly targets and consistency rates.

MANUAL PERCENTAGE:

Allow direct progress updates from 0–100%.

CUSTOM UNITS:

Allow user-defined measurement units.

Support multiple metrics within one journey.

Allow progress corrections, undo actions and historical logs.

Starting progress must not generate fake streaks, learning
sessions or historical XP.

==================================================
11. DASHBOARD
==================================================

Create a clean and premium dashboard containing:

- Personalised greeting.
- Current date.
- Global streak.
- Current level.
- XP progress.
- Today's completion percentage.
- Today's scheduled activities.
- Active journeys.
- Quick progress actions.
- Continue where you left off.
- Contribution heatmap.
- Upcoming deadlines.
- Recently completed journeys.
- Neglected journeys.
- Weekly statistics.
- Upcoming achievements.
- Contextual motivation.

Example journey card:

Premiere Pro Masterclass
26 / 100 videos
26% completed
12-day streak
Today 1 / 3 videos
74 videos remaining
Next: Lecture 27

Actions:
+1 Video
Continue
Start Focus

Avoid clutter and excessive dashboard cards.

==================================================
12. TODAY PAGE
==================================================

Create a dedicated daily command centre.

Sections:

- Start here.
- Top priorities.
- Scheduled activities.
- Remaining workload.
- Optional activities.
- Completed today.

Allow:

- Quick progress logging.
- Task completion.
- Focus sessions.
- Rescheduling.
- Quick notes.
- Planned rest days.

Include Minimum Effort Mode.

Example:

Normal target: 5 videos.
Minimum target: 1 video.

Normal target: 20 pages.
Minimum target: 2 pages.

Normal target: 60 minutes.
Minimum target: 10 minutes.

Encourage consistency without overwhelming the user.

==================================================
13. STREAK ENGINE
==================================================

Implement:

- Individual journey streaks.
- Global streak.
- Perfect day streak.
- Weekly consistency streak.
- Longest historical streak.
- Comeback achievements.

Rules:

- Minimum daily target maintains the journey streak.
- Full target completes the daily goal.
- Global streak requires meaningful progress.
- Perfect day requires all scheduled full targets.
- Rest days neither break nor increase journey streaks.
- Paused journeys preserve their existing streak.
- An incomplete current day must not prematurely break a streak.
- Support configurable streak freezes.
- Support vacation and sick-day modes.
- Preserve historical schedules and targets.
- Prevent duplicate progress events.
- Correctly recalculate historical edits.
- Default timezone Asia/Kolkata.
- Support other user-configurable timezones.

All authoritative calculations must happen on the backend.

==================================================
14. ACTIVITY HEATMAP
==================================================

Create an interactive GitHub-inspired contribution heatmap.

Support:

- Daily activity intensity.
- Individual journey heatmaps.
- Global heatmap.
- Monthly and yearly views.
- Category filters.
- Date selection.
- Rest-day indicators.
- Milestone indicators.
- Detailed activity tooltips.

Selecting a date displays:

- Completed activities.
- Progress recorded.
- Time spent.
- XP earned.
- Journal entries.
- Goals achieved.

Use normalised intensity measurements to compare different
types of activities fairly.

==================================================
15. JOURNEY DETAIL PAGE
==================================================

Each journey should have a dedicated page containing:

- Overview
- Progress
- Current and longest streak
- Daily targets
- Time invested
- Completion forecast
- Progress trends
- Calendar
- Heatmap
- Tasks
- Milestones
- Journal
- Resources
- Session history
- Next action

Allow editing, pausing, resuming, archiving, completing,
reopening and exporting journeys.

==================================================
16. FOCUS TIMER
==================================================

Implement:

- Pomodoro.
- Stopwatch.
- Countdown.
- Custom focus sessions.
- Configurable breaks.
- Pause and resume.
- Manual session correction.
- Session notes.
- Automatic duration tracking.
- Persistent timer across application restarts.
- Prevention of duplicate running sessions.
- Menu bar or system tray timer display.
- Native completion notifications.

Allow the timer to remain active when the application
window is minimised.

==================================================
17. JOURNAL AND LEARNING LOG
==================================================

Support timestamped journal entries containing:

- What I completed.
- What I learned.
- Problems encountered.
- Solutions.
- Next action.
- Confidence level.
- Time spent.
- Images.
- Attachments.
- Links.
- Markdown.
- Code snippets.

When reopening an inactive journey, prominently display
the last journal entry and next action.

Create a searchable global activity timeline.

==================================================
18. GAMIFICATION
==================================================

Implement an optional XP and level system.

Suggested XP rewards:

- Minimum daily goal: 10 XP.
- Full daily goal: 25 XP.
- Focus session: 15 XP.
- Journal entry: 10 XP.
- Milestone completion: 100 XP.
- Book completion: 250 XP.
- Course completion: 500 XP.
- Major project completion: 1000 XP.
- 30-day streak: 300 XP.

Include:

- Levels.
- XP progress.
- Achievement badges.
- Personal records.
- Milestone celebrations.
- Reward history.
- Configurable personal rewards.

Prevent repeated toggling or editing from generating
duplicate XP.

Keep gamification mature and optional.

==================================================
19. SMART REMINDERS
==================================================

Implement native desktop notifications and an in-app inbox.

Support:

- Morning planning reminders.
- Individual journey reminders.
- Inactivity reminders.
- Streak protection.
- Upcoming deadlines.
- Completion encouragement.
- Evening summaries.
- Weekly reviews.

Example messages:

"You are only 8 videos away from finishing your course."

"Your 14-day streak is waiting. Complete one small activity."

"You haven't worked on your ESP32 project for six days.
Your next task was configuring MQTT."

Implement:

- Quiet hours.
- Snooze.
- Configurable frequency.
- Timezone-aware scheduling.
- Notification preferences.
- Duplicate prevention across devices where practical.

Clearly document which notifications require the desktop
application or background process to be running.

Avoid guilt-based notifications.

==================================================
20. ANALYTICS
==================================================

Implement:

- Daily, weekly, monthly and yearly reports.
- Learning hours.
- Focus session statistics.
- Journey completion rates.
- Consistency percentages.
- Longest streaks.
- Most productive days.
- Most productive hours.
- Time distribution.
- Progress trends.
- Personal records.
- Estimated completion dates.
- Required daily pace.
- Comparisons with previous periods.

Generate automatic weekly and monthly summaries.

==================================================
21. IDEA VAULT
==================================================

Create a dedicated place to store future ideas.

Each idea includes:

- Title
- Description
- Category
- Estimated difficulty
- Estimated cost
- Required skills
- Resources
- Priority
- Notes

Support converting ideas into active journeys.

Allow a configurable maximum active journey limit.

When the limit is reached, suggest completing, pausing
or archiving an existing journey before starting another.

Highlight journeys above 80% completion.

Detect neglected journeys and suggest small next actions.

==================================================
22. LEARNING RETENTION
==================================================

Allow users to distinguish course completion from actual
skill development.

Support tracking:

- Videos completed.
- Practical exercises.
- Understanding.
- Revision.
- Independent implementation.
- Self-assessments.

Future extensions:

- Flashcards.
- Spaced repetition.
- Practice quizzes.
- Optional AI learning assistant.

==================================================
23. UI AND UX
==================================================

Design a premium desktop-first productivity application.

Take inspiration from the quality and interaction patterns
of Linear, Things 3, Raycast, Apple Fitness, GitHub and
Duolingo while creating an original visual identity.

Requirements:

- Beautiful typography.
- Excellent spacing.
- Minimal interface.
- Subtle depth.
- Restrained colours.
- Smooth transitions.
- Platform-aware styling.
- High-quality charts.
- Light and dark themes.
- System theme support.
- Collapsible sidebar.
- Responsive window resizing.
- Keyboard navigation.
- Accessible contrast.
- Reduced motion support.
- Native context menu integration where suitable.

Avoid:

- Generic AI-generated dashboard appearance.
- Excessive gradients.
- Excessive glassmorphism.
- Oversized cards.
- Excessive emojis.
- Unnecessary decorative elements.
- Browser-style navigation inside the desktop application.
- Fake functionality.
- Placeholder buttons.

Sidebar navigation:

- Today
- Dashboard
- Journeys
- Calendar
- Focus
- Journal
- Analytics
- Idea Vault
- Achievements
- Settings

Include:

- Command palette using Cmd+K or Ctrl+K.
- Global search.
- Quick add.
- Keyboard shortcuts.
- Undo actions.
- Empty states.
- Loading states.
- Error handling.
- Offline indicator.
- Sync status.
- Native title bar integration.

==================================================
24. SECURITY AND DATA INTEGRITY
==================================================

Follow secure development practices.

Requirements:

- Validate all backend inputs.
- Use parameterised database queries.
- Apply proper authentication and authorisation.
- Prevent cross-user access.
- Use least-privilege Tauri capabilities.
- Restrict sensitive native commands.
- Configure a sensible Content Security Policy.
- Avoid remote executable UI content.
- Never expose database credentials to clients.
- Store credentials securely.
- Configure reasonable file upload limits.
- Avoid logging secrets.
- Support session revocation.
- Support data export and backups.
- Use transactional progress and XP updates.

==================================================
25. TESTING AND RELEASE
==================================================

Implement:

- Rust unit tests.
- Backend integration tests.
- Frontend component tests.
- End-to-end tests where practical.
- Database migration tests.
- API contract tests.
- Offline synchronisation tests.
- Cross-platform build verification.

Specifically test:

- Progress calculations.
- Weighted milestones.
- Timezone boundaries.
- Missed days.
- Rest days.
- Streak freezes.
- Historical edits.
- XP duplication.
- Offline conflicts.
- Duplicate API requests.
- Timer recovery.
- Authentication.
- Device sessions.
- Server connectivity failures.

Set up GitHub Actions for:

- Windows builds.
- macOS builds.
- Backend Docker builds.
- Automated tests.
- Formatting and linting.

Generate platform-appropriate development installers.

Document production code signing, macOS notarisation and
release requirements separately.

Do not claim successful platform verification unless the
build or test actually ran on that platform.

==================================================
26. DEVELOPMENT MILESTONES
==================================================

M0 — Architecture and planning
- Product specification.
- Architecture.
- Database design.
- Dependency decisions.
- API design.
- Design system.
- Implementation plan.

M1 — Foundation
- Monorepo.
- Tauri desktop shell.
- React frontend.
- Rust Axum server.
- PostgreSQL.
- Docker Compose.
- Health endpoint.
- Basic server connection.

M2 — Authentication and onboarding
- Server configuration.
- Account setup.
- Login.
- Secure token storage.
- Session management.
- Application shell.

M3 — Journey management
- Journey CRUD.
- Tracking methods.
- Progress logging.
- History.
- Targets.
- Scheduling.

M4 — Daily discipline
- Dashboard.
- Today page.
- Streak engine.
- Heatmap.
- Quick actions.
- Minimum effort mode.

M5 — Project management
- Tasks.
- Subtasks.
- Weighted milestones.
- Idea Vault.
- Next actions.

M6 — Focus and journal
- Focus timer.
- Session management.
- Journal.
- Timeline.

M7 — Gamification
- XP.
- Levels.
- Achievements.
- Personal rewards.

M8 — Notifications and analytics
- Desktop notifications.
- Smart reminders.
- Reports.
- Predictions.
- Charts.

M9 — Offline and synchronisation
- SQLite cache.
- Offline queue.
- Conflict resolution.
- Real-time updates.
- Device synchronisation.

M10 — Desktop native experience
- macOS integration.
- Windows integration.
- System tray.
- Menu bar.
- Keyboard shortcuts.
- Performance optimisation.

M11 — Production readiness
- Installers.
- CI/CD.
- Backups.
- Restore verification.
- Security review.
- Deployment documentation.
- Final testing.

M12 — Future expansion
- Mobile compatibility assessment.
- iOS and Android clients.
- Optional AI features.
- Hardware integration.
- Advanced learning features.

The first personally usable online desktop version should
be available after M4.

Do not wait for all milestones to be complete before making
the application usable.

==================================================
27. DEVELOPMENT WORKFLOW
==================================================

Maintain the following documents:

- README.md
- AGENTS.md
- PRODUCT_SPEC.md
- ARCHITECTURE.md
- DATABASE.md
- API.md
- DESIGN_SYSTEM.md
- ROADMAP.md
- PROGRESS.md
- DECISIONS.md
- DEPLOYMENT.md
- LEARNING.md
- TESTING.md

Update relevant documentation as development progresses.

At the end of every milestone provide:

1. What was implemented.
2. Files created or modified.
3. Architecture decisions.
4. How the implementation works.
5. Commands to run locally.
6. Manual testing instructions.
7. Automated test results.
8. Known limitations.
9. Concepts I should learn.
10. Recommended next milestone.

Explain important Rust, TypeScript, database and networking
concepts in beginner-friendly language.

I want to learn while developing this product.

Avoid unnecessary abstractions and overengineering.

Do not silently change the technology stack.

Do not introduce unrelated features.

Do not commit secrets or credentials.

Do not deploy to my live homelab or modify existing server
configuration without explicit instructions.

==================================================
28. FIRST TASK
==================================================

Start with M0 only.

Inspect the existing repository if present.

Create the planning documentation and provide:

- Complete architecture.
- Recommended monorepo structure.
- Technology compatibility assessment.
- Database entity relationships.
- Proposed API endpoints.
- Authentication flow.
- Synchronisation architecture.
- Desktop and server communication flow.
- Streak calculation specification.
- Progress calculation specification.
- UI page hierarchy.
- Implementation milestones.
- Development prerequisites for macOS and Windows.
- Homelab deployment plan.
- Potential technical risks.
- Recommended simplifications.

Identify conflicting requirements before implementation.

Do not implement the application yet.

Complete M0, present the architecture and wait for my review.