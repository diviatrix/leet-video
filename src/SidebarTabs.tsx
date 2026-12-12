import { useState, type ReactNode } from "react";
import Tabs from "./Tabs";
import type { TFn } from "./i18n";

type TabId =
  | "markers"
  | "dynamics"
  | "tracks"
  | "library"
  | "transcript"
  | "highlights"
  | "export"
  | "overlays";

interface Props {
  t: TFn;
  markers: ReactNode;
  dynamics: ReactNode;
  tracks: ReactNode;
  library: ReactNode;
  transcript: ReactNode;
  highlights: ReactNode;
  exporter: ReactNode;
  overlays: ReactNode;
}

const TABS: TabId[] = [
  "markers",
  "dynamics",
  "tracks",
  "library",
  "transcript",
  "highlights",
  "export",
  "overlays",
];

export default function SidebarTabs({
  t,
  markers,
  dynamics,
  tracks,
  library,
  transcript,
  highlights,
  exporter,
  overlays,
}: Props) {
  const [tab, setTab] = useState<TabId>("markers");

  return (
    <div className="sidebar-tabs">
      <Tabs
        className="sidebar-tabs-bar"
        tabs={TABS.map((id) => ({ id, label: t(`sidebar.tab_${id}`) }))}
        active={tab}
        onSelect={(id) => setTab(id as TabId)}
      />
      <div className="sidebar-tabs-body">
        {tab === "markers" && markers}
        {tab === "dynamics" && dynamics}
        {tab === "tracks" && tracks}
        {tab === "library" && library}
        {tab === "transcript" && transcript}
        {tab === "highlights" && highlights}
        {tab === "export" && exporter}
        {tab === "overlays" && overlays}
      </div>
    </div>
  );
}
