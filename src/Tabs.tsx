export interface TabDef {
  id: string;
  label: string;
}

interface Props {
  tabs: TabDef[];
  active: string;
  onSelect: (id: string) => void;
  className?: string;
}

export default function Tabs({ tabs, active, onSelect, className }: Props) {
  return (
    <div className={className ? `tabs ${className}` : "tabs"} role="tablist">
      {tabs.map((tab) => (
        <button
          key={tab.id}
          type="button"
          role="tab"
          className="tab"
          data-active={active === tab.id || undefined}
          onClick={() => onSelect(tab.id)}
        >
          {tab.label}
        </button>
      ))}
    </div>
  );
}
