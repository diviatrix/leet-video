import { useEffect, useState, type ReactNode } from "react";
import Tabs from "./Tabs";
import type { TFn } from "./i18n";
import type { Selection } from "./selection";

type TabId = "inspector" | "project" | "generation" | "export";
type GenId = "transcript" | "highlights" | "analysis";

interface Props {
  t: TFn;
  selection: Selection;
  inspector: ReactNode;
  project: ReactNode;
  transcript: ReactNode;
  highlights: ReactNode;
  analysis: ReactNode;
  exporter: ReactNode;
}

const TABS: TabId[] = ["inspector", "project", "generation", "export"];
const GEN_TABS: GenId[] = ["transcript", "highlights", "analysis"];

export default function SidebarTabs({
  t,
  selection,
  inspector,
  project,
  transcript,
  highlights,
  analysis,
  exporter,
}: Props) {
  const [tab, setTab] = useState<TabId>("project");
  const [gen, setGen] = useState<GenId>("transcript");
  const selectionKey = `${selection.clipIds.join(",")}|${selection.trackIds.join(",")}|${selection.object?.key ?? ""}`;
  useEffect(() => {
    if (selection.clipIds.length > 0 || selection.trackIds.length > 0 || selection.object) {
      setTab("inspector");
    }
  }, [selectionKey]);
  return (
    <div className="sidebar-tabs">
      <Tabs
        className="sidebar-tabs-bar sidebar-tabs-primary"
        tabs={TABS.map((id) => ({ id, label: t(`sidebar.tab_${id}`) }))}
        active={tab}
        onSelect={(id) => setTab(id as TabId)}
      />
      <div className="sidebar-tabs-body">
        {tab === "inspector" && inspector}
        {tab === "project" && project}
        {tab === "generation" && (
          <div className="sidebar-gen">
            <Tabs
              className="sidebar-tabs-bar sidebar-tabs-secondary"
              tabs={GEN_TABS.map((id) => ({ id, label: t(`sidebar.tab_${id}`) }))}
              active={gen}
              onSelect={(id) => setGen(id as GenId)}
            />
            <div className="sidebar-gen-body">
              {gen === "transcript" && transcript}
              {gen === "highlights" && highlights}
              {gen === "analysis" && analysis}
            </div>
          </div>
        )}
        {tab === "export" && (
          <div className="sidebar-export">
            {exporter}
          </div>
        )}
      </div>
    </div>
  );
}
