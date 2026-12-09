import { useState, type ReactNode } from "react";
import Tabs from "./Tabs";
import type { TFn } from "./i18n";

type TabId = "markers" | "dynamics" | "transcript" | "highlights" | "export";

interface Props {
  t: TFn;
  markers: ReactNode;
  dynamics: ReactNode;
  transcript: ReactNode;
  highlights: ReactNode;
  exporter: ReactNode;
}

const TABS: TabId[] = ["markers", "dynamics", "transcript", "highlights", "export"];

export default function SidebarTabs({
  t,
  markers,
  dynamics,
  transcript,
  highlights,
  exporter,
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
        {tab === "transcript" && transcript}
        {tab === "highlights" && highlights}
        {tab === "export" && exporter}
      </div>
    </div>
  );
}
