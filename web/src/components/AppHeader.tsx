import {
  HomeIcon,
  HouseIcon,
  MenuIcon,
  MessageSquareIcon,
  MicIcon,
  MoonIcon,
  SearchIcon,
  SettingsIcon,
  ShieldIcon,
  SunIcon,
  UserIcon,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button, buttonVariants } from "@/components/ui/button";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@/components/ui/sheet";
import { cn } from "cn";
import { isRtl, type Messages } from "../i18n";
import { hrefFor } from "../routes";
import type { Dashboard, Tab, Theme, UiState } from "../types";
import { KlarBrand } from "./KlarBrand";
import { lotseCopy } from "./lotse/lotseCopy";
import { telemetryCopy } from "./telemetry/telemetryCopy";
import { TrainerToggle } from "./TrainerDock";

const tabIcons: Record<Tab, typeof HomeIcon> = {
  home: HomeIcon,
  voice: MicIcon,
  conversations: MessageSquareIcon,
  rules: ShieldIcon,
  house: HouseIcon,
  settings: SettingsIcon,
};

const navTabs: Tab[] = ["home", "voice", "conversations", "rules", "house", "settings"];

export function AppHeader({
  ui,
  dashboard,
  locale,
  theme,
  buildId,
  booted,
  navOpen,
  trainerOpen,
  t,
  onNavOpenChange,
  onTrainerOpenChange,
  onOpenQuick,
  onToggleTheme,
  onGo,
}: {
  ui: UiState;
  dashboard: Dashboard | null;
  locale: string;
  theme: Theme;
  buildId: string;
  booted: boolean;
  navOpen: boolean;
  trainerOpen: boolean;
  t: Messages;
  onNavOpenChange: (open: boolean) => void;
  onTrainerOpenChange: (open: boolean) => void;
  onOpenQuick?: () => void;
  onToggleTheme: () => void;
  onGo: (tab: Tab, extra?: Partial<Pick<UiState, "voice_view" | "house_view" | "rules_view" | "settings_view">>) => void;
}) {
  const copy = lotseCopy(locale);
  const tCopy = telemetryCopy(locale);
  const openCount = dashboard
    ? dashboard.assignment.filter((row) => row.confidence !== "high" && !ui.dismissed.includes(row.entity_id)).length
    : 0;

  const renderLink = (tab: Tab, compact: boolean) => {
    const Icon = tabIcons[tab];
    const active = ui.tab === tab;
    return (
      <a
        key={tab}
        href={hrefFor(tab, ui)}
        className={cn(
          buttonVariants({ variant: active ? "secondary" : "ghost", size: compact ? "sm" : "default" }),
          compact ? "topbar-nav-link" : "w-full justify-start",
          active && compact && "is-active",
        )}
        aria-current={active ? "page" : undefined}
        onClick={() => onNavOpenChange(false)}
      >
        <Icon data-icon="inline-start" className="size-4" />
        <span>{t[tab]}</span>
      </a>
    );
  };

  return (
    <>
      <Sheet open={navOpen} onOpenChange={onNavOpenChange}>
        <SheetContent side={isRtl(locale) ? "right" : "left"} id="klar-nav" closeLabel={t.close} className="bg-background text-foreground w-64 p-0">
          <SheetHeader>
            <SheetTitle className="px-4 pt-2"><KlarBrand /></SheetTitle>
          </SheetHeader>
          <nav className="flex flex-col gap-1 px-3 pb-4" aria-label="Klar!">
            {navTabs.map((tab) => renderLink(tab, false))}
          </nav>
          {buildId ? <p className="px-4 pb-4 text-xs mono text-muted-foreground">{buildId}</p> : null}
        </SheetContent>
      </Sheet>

      <header className="topbar">
        <div className="topbar-start">
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            className="lg:hidden"
            aria-label={t.menu}
            aria-expanded={navOpen}
            aria-controls="klar-nav"
            onClick={() => onNavOpenChange(true)}
          >
            <MenuIcon />
          </Button>
          <a href="#/" className="topbar-brand-link" aria-label={t.home}>
            <KlarBrand />
          </a>
          <nav className="topbar-nav hidden lg:flex" aria-label="Primary">
            {navTabs.map((tab) => renderLink(tab, true))}
          </nav>
        </div>

        <div className="topbar-end">
          {onOpenQuick ? (
            <button
              type="button"
              className="klar-quick-trigger"
              onClick={onOpenQuick}
              aria-label={tCopy.quickTrigger}
              title={`${tCopy.quickTrigger} (⌘K)`}
            >
              <SearchIcon className="size-3.5 shrink-0" aria-hidden="true" />
              <span className="hidden 2xl:inline">{tCopy.quickTrigger}</span>
              <kbd className="lotse-kbd hidden md:inline">⌘K</kbd>
            </button>
          ) : null}
          <div className="status">
            {buildId ? <Badge variant="outline" className="hidden 2xl:inline-flex status-hide-when-dock" title="Build">{buildId}</Badge> : null}
            {openCount > 0 ? (
              <button
                type="button"
                className="status-badge-btn inline-flex"
                onClick={() => onGo("house", { house_view: "calibrate" })}
              >
                <Badge variant="default">
                  {openCount} {t.open}
                </Badge>
              </button>
            ) : null}
          </div>
          <Button
            type="button"
            variant={ui.tab === "voice" && ui.voice_view === "profile" ? "secondary" : "ghost"}
            size="icon-sm"
            title={locale.toLowerCase().startsWith("de") ? "Mein Profil" : "My Profile"}
            aria-label={locale.toLowerCase().startsWith("de") ? "Mein Profil" : "My Profile"}
            onClick={() => onGo("voice", { voice_view: "profile" })}
          >
            <UserIcon className="size-4" />
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            title={copy.themeToggle}
            aria-label={copy.themeToggle}
            onClick={onToggleTheme}
          >
            {theme === "light" ? <MoonIcon className="size-4" /> : <SunIcon className="size-4" />}
          </Button>
          {booted ? <TrainerToggle open={trainerOpen} onOpenChange={onTrainerOpenChange} t={t} /> : null}
        </div>
      </header>
    </>
  );
}
