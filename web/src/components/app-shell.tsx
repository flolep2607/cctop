import { useState, type ReactNode } from "react";
import { Link, useLocation } from "wouter";
import { ChevronLeft, Eye, Search } from "lucide-react";
import { cn } from "@/lib/utils";
import { CAN_ACT, config } from "@/lib/config";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/kbd";
import { Badge } from "@/components/ui/badge";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { CommandPalette, type Shared } from "./command-palette";
import { DashboardAddress } from "./address";
import { AccessButton } from "./access";
import { ThemeToggle } from "./theme";
import { go, PAGES } from "./nav";

const mac = /Mac|iPhone|iPad/.test(navigator.platform || "");

const PHONE_NAV = "text-muted-foreground flex h-14 flex-1 flex-col items-center justify-center gap-0.5 text-[11px]";

// The frame every page sits in: one row of header — name, pages, the palette,
// the theme — and the page below it filling the rest of the window. Pages
// decide for themselves what scrolls; the header never does.
//
// A phone has the pages along the bottom, where a thumb is. A page opened from
// another gives `phoneTitle` instead: the header becomes a way back and what
// the page is, and the bottom belongs to the page.
//
// `live` is what a page already holds of the session table and the tabs, for
// the palette to list rather than fetch again — see `CommandPalette`.
export function AppShell({ children, right, live, phoneTitle }: { children: ReactNode; right?: ReactNode; live?: Shared; phoneTitle?: ReactNode }) {
  const [open, setOpen] = useState(false);
  const [pathname, navigate] = useLocation();
  const current = (p: string) => (p === "/" ? pathname === "/" : pathname.startsWith(p));
  return (
    <div className="flex h-[var(--app-h,100dvh)] flex-col">
      {phoneTitle && (
        <header className="touch-targets flex h-12 shrink-0 items-center gap-1 border-b pr-3 sm:hidden">
          <Button variant="ghost" size="icon" onClick={() => navigate("/")} aria-label="Back to the sessions">
            <ChevronLeft className="size-5" />
          </Button>
          {phoneTitle}
        </header>
      )}
      <header className={cn("touch-targets bg-background/80 supports-backdrop-filter:backdrop-blur flex h-12 shrink-0 items-center gap-1 border-b px-3 sm:gap-3 sm:px-4", phoneTitle && "max-sm:hidden")}>
        <Link
          href="/"
          onClick={(e) => {
            e.preventDefault();
            go(navigate, "/");
          }}
          className="flex items-baseline gap-1.5 pr-1 font-semibold tracking-tight"
        >
          cctop
          <span className="text-muted-foreground hidden font-mono text-[11px] font-normal sm:inline">{config.version}</span>
        </Link>
        <nav className="flex items-center gap-0.5 max-sm:hidden" aria-label="Pages">
          {PAGES.map((p) => (
            <a
              key={p.path}
              href={p.path}
              onClick={(e) => {
                e.preventDefault();
                go(navigate, p.path);
              }}
              aria-current={current(p.path) ? "page" : undefined}
              title={p.label}
              className={cn(
                "text-muted-foreground hover:text-foreground hover:bg-muted rounded-md px-2 py-1 text-sm transition-colors",
                current(p.path) && "bg-muted text-foreground font-medium",
              )}
            >
              {/* Below lg the icons alone: with the labels, the name, the
                  search and what the page adds are wider than a phone either
                  way up, and a header that overflows drags the whole page
                  sideways. The label stays
                  for screen readers, and the title for a long press. */}
              <p.icon className="inline size-4 align-[-3px] lg:mr-1 lg:size-3.5 lg:align-[-2px]" />
              <span className="max-lg:sr-only">{p.label}</span>
            </a>
          ))}
        </nav>
        <div className="flex-1" />
        {right}
        {/* The full link only: the read-only page has no address to choose. */}
        {CAN_ACT && <DashboardAddress />}
        {/* The full link or the owner's login: the server refuses anyone
            else the list, and the button then draws nothing. */}
        {CAN_ACT && <AccessButton />}
        {/* Said once, in the header, rather than discovered per button: the
            read-only link is the second one `cctop serve` prints and the
            easier one to click by mistake. */}
        {!CAN_ACT && (
          <Tooltip>
            <TooltipTrigger asChild>
              <Badge variant="outline" className="text-warning border-warning/40 cursor-help gap-1 font-normal max-sm:gap-0">
                <Eye className="size-3" />
                <span className="max-sm:sr-only">View only</span>
              </Badge>
            </TooltipTrigger>
            <TooltipContent className="max-w-72 text-xs leading-relaxed">
              This link can watch but not act: no answers, terminals or launches. To act, open the first link <code>cctop serve</code> printed — the
              “serving on” one, not the “read-only link”.
            </TooltipContent>
          </Tooltip>
        )}
        <Button variant="outline" size="sm" className="text-muted-foreground gap-2 max-sm:hidden" onClick={() => setOpen(true)}>
          <Search />
          Go to…
          <Kbd>{mac ? "⌘K" : "Ctrl K"}</Kbd>
        </Button>
        <ThemeToggle />
      </header>
      <main className="flex min-h-0 flex-1 flex-col">{children}</main>
      {!phoneTitle && (
        <nav data-phone-nav="" className="bg-background flex shrink-0 border-t pb-[env(safe-area-inset-bottom)] sm:hidden" aria-label="Pages">
          {PAGES.map((p) => (
            <a
              key={p.path}
              href={p.path}
              onClick={(e) => {
                e.preventDefault();
                go(navigate, p.path);
              }}
              aria-current={current(p.path) ? "page" : undefined}
              className={cn(PHONE_NAV, current(p.path) && "text-primary font-medium")}
            >
              <p.icon className="size-5" />
              {p.label}
            </a>
          ))}
          <button type="button" onClick={() => setOpen(true)} className={PHONE_NAV}>
            <Search className="size-5" />
            Go to
          </button>
        </nav>
      )}
      <CommandPalette open={open} setOpen={setOpen} shared={live} />
    </div>
  );
}
