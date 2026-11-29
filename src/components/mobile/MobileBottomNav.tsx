import type { Route } from "../../app/routes";
import { T } from "../../lib/strings";
import { IkonCari, IkonStatistik, IkonPengaturan } from "../icons";
import { triggerHaptic } from "../../lib/mobileSensors";

interface MobileBottomNavProps {
  route: Route;
  onNavigate: (r: Route) => void;
}

export function MobileBottomNav({ route, onNavigate }: MobileBottomNavProps) {
  const tabs: { id: Route; label: string; icon: React.ReactNode }[] = [
    { id: "search", label: T.navCari, icon: <IkonCari size={18} /> },
    {
      id: "library",
      label: T.navLibrary,
      icon: (
        <svg
          width={18}
          height={18}
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1-2.5-2.5Z" />
          <path d="M6 6h10" />
          <path d="M6 10h10" />
        </svg>
      ),
    },
    { id: "stats", label: T.navStats, icon: <IkonStatistik size={18} /> },
    { id: "settings", label: T.navPengaturan, icon: <IkonPengaturan size={18} /> },
  ];

  return (
    <nav className="mob-bottomnav" aria-label="Mobile Navigation">
      {tabs.map((tab) => {
        const aktif = route === tab.id;
        return (
          <button
            key={tab.id}
            type="button"
            className="mob-nav-btn"
            aria-current={aktif ? "page" : undefined}
            onClick={() => {
              triggerHaptic(8);
              onNavigate(tab.id);
            }}
          >
            <span className="mob-nav-icon" style={{ display: "inline-flex" }}>
              {tab.icon}
            </span>
            <span>{tab.label}</span>
          </button>
        );
      })}
    </nav>
  );
}
