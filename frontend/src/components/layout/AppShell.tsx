import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Link, Outlet, useMatch, useNavigate } from "react-router-dom";
import { useAuth } from "../../auth/useAuth";
import { useConfig } from "../../api/queries";
import { useCurrentGroup } from "../../state/currentGroup";
import { isDemo } from "../../demo";
import { Avatar } from "../ui/Avatar";
import { useDismissableMenu } from "../ui/useDismissableMenu";
import { ToastStack } from "../ui/Toast";
import { ConfettiBurst } from "../ui/ConfettiBurst";
import { DemoBanner } from "./DemoBanner";
import { GroupSwitcher } from "./GroupSwitcher";

export function AppShell() {
  const { status, user, logout } = useAuth();
  const onSignInPage = useMatch("/signin") !== null;
  const { data: config } = useConfig();
  const memberships = useMemo(() => config?.memberships ?? [], [config]);
  const { currentGroupId, setCurrentGroup } = useCurrentGroup();
  const navigate = useNavigate();
  const urlGroupId = useMatch({ path: "/g/:groupId", end: false })?.params.groupId;
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  // Default the current group to the first membership whenever there is no
  // valid selection (fresh session, or the previously-selected group was left).
  useEffect(() => {
    if (memberships.length === 0) return;
    if (memberships.some((m) => m.groupId === currentGroupId)) return;
    setCurrentGroup(memberships[0]!.groupId);
  }, [memberships, currentGroupId, setCurrentGroup]);

  // A group page reached by URL (a push notification, a shared link) makes its
  // group current, so the switcher and Home agree with what's on screen.
  // Picking another group navigates away from `/g/`, so this never undoes it.
  useEffect(() => {
    if (urlGroupId && memberships.some((m) => m.groupId === urlGroupId)) {
      setCurrentGroup(urlGroupId);
    }
  }, [urlGroupId, memberships, setCurrentGroup]);

  const closeMenu = useCallback(() => setMenuOpen(false), []);
  useDismissableMenu(menuRef, menuOpen, closeMenu);

  return (
    <div className="canvas-bg min-h-screen">
      <div className="app-container">
        {/* Outside the sticky bar: inside, it would make the bar taller than a page's
            PageHeader, which then pins over only part of it. */}
        {isDemo && <DemoBanner />}
        {/* A page's sticky PageHeader shares z-30 and comes later, so it paints over
            this bar; lift the bar while one of its menus is open so the menu isn't hidden. */}
        <header className="sticky top-0 z-30 border-b border-ink/5 bg-mist/90 pt-[env(safe-area-inset-top)] backdrop-blur has-[[role=menu]]:z-40">
          <div className="flex h-14 items-center justify-between gap-3 pl-[max(1rem,env(safe-area-inset-left))] pr-[max(1rem,env(safe-area-inset-right))]">
            <div className="flex min-w-0 items-center gap-2">
              <Link
                to="/"
                className="grid h-8 w-8 shrink-0 place-items-center rounded-2xl bg-ink font-display font-bold text-cream"
                aria-label="Home"
              >
                O
              </Link>
              {status === "authenticated" && (
                <GroupSwitcher
                  memberships={memberships}
                  currentGroupId={currentGroupId}
                  onPick={(groupId) => {
                    setCurrentGroup(groupId);
                    navigate("/");
                  }}
                />
              )}
            </div>

            <div ref={menuRef} className="relative shrink-0">
              {status === "authenticated" ? (
                <>
                  <button
                    onClick={() => setMenuOpen((v) => !v)}
                    aria-label="Account menu"
                    aria-haspopup="menu"
                    aria-expanded={menuOpen}
                  >
                    <Avatar name={user?.name ?? user?.email ?? "?"} size="sm" />
                  </button>
                  {menuOpen && (
                    <div
                      role="menu"
                      className="absolute right-0 z-40 mt-2 w-44 rounded-2xl border border-line bg-white p-1 shadow-pop"
                    >
                      <Link
                        role="menuitem"
                        to="/settings"
                        onClick={() => setMenuOpen(false)}
                        className="block rounded-xl px-3 py-2 text-sm font-semibold hover:bg-cream"
                      >
                        Settings
                      </Link>
                      <button
                        role="menuitem"
                        onClick={() => {
                          setMenuOpen(false);
                          void logout();
                        }}
                        className="w-full rounded-xl px-3 py-2 text-left text-sm font-semibold text-inkmuted hover:bg-cream"
                      >
                        {isDemo ? "Exit demo" : "Sign out"}
                      </button>
                    </div>
                  )}
                </>
              ) : status === "unauthenticated" && !onSignInPage ? (
                <Link
                  to="/signin"
                  className="rounded-full bg-ink px-3 py-1.5 text-sm font-semibold text-cream"
                >
                  Sign in
                </Link>
              ) : null}
            </div>
          </div>
        </header>

        <Outlet />
      </div>
      <ToastStack />
      <ConfettiBurst />
    </div>
  );
}
