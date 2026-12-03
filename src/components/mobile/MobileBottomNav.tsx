import type { Route } from "../../app/routes";
import { IkonCari, IkonTambah } from "../icons";
import { triggerHaptic } from "../../lib/mobileSensors";

interface MobileBottomNavProps {
  route: Route;
  onNavigate: (r: Route) => void;
  onOpenCreate: () => void;
}

export function MobileBottomNav({ route, onNavigate, onOpenCreate }: MobileBottomNavProps) {
  const tabs: {
    id: Route | "create";
    label: string;
    icon: React.ReactNode;
    onPress: () => void;
    active: boolean;
  }[] = [
    {
      id: "home",
      label: "HOME",
      active: route === "home",
      onPress: () => onNavigate("home"),
      icon: (
        <svg
          width={18}
          height={18}
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        >
          <path d="M3 10.5L12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1v-9.5z" />
        </svg>
      ),
    },
    {
      id: "search",
      label: "SEARCH",
      active: route === "search",
      onPress: () => onNavigate("search"),
      icon: <IkonCari size={18} />,
    },
    {
      id: "library",
      label: "KOLEKSI",
      active: route === "library",
      onPress: () => onNavigate("library"),
      icon: (
        <svg
          width={18}
          height={18}
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        >
          <path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1-2.5-2.5Z" />
          <path d="M6 6h10" />
          <path d="M6 10h10" />
        </svg>
      ),
    },
    {
      id: "create",
      label: "BUAT",
      active: false,
      onPress: onOpenCreate,
      icon: <IkonTambah size={18} />,
    },
  ];

  return (
    <nav className="mob-bottomnav" aria-label="Mobile Navigation">
      {tabs.map((tab) => (
        <button
          key={tab.id}
          type="button"
          className="mob-nav-btn"
          aria-current={tab.active ? "page" : undefined}
          onClick={() => {
            triggerHaptic(8);
            tab.onPress();
          }}
        >
          <span
            className="mob-nav-icon"
            style={{
              display: "inline-flex",
              color: tab.active ? "var(--accent)" : "currentColor",
            }}
          >
            {tab.icon}
          </span>
          <span>{tab.label}</span>
        </button>
      ))}
    </nav>
  );
}
