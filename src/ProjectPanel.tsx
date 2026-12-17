import { useEffect, useState } from "react";
import {
  Button,
  EmptyState,
  IconButton,
  isControlClick,
  ItemRow,
  Panel,
  PanelBody,
  PanelHead,
  TextField,
  TextInput,
} from "./ui/kit";
import { api } from "./api";
import { reportError } from "./errors";
import type { TFn } from "./i18n";
import { basename } from "./time";
import type { DataProposal, ImportKind, ImportRecord } from "./types";
import type { ProjectApi } from "./useProject";

interface Props {
  t: TFn;
  project: ProjectApi;
  currentTime: number;
  onRowSelect: (record: ImportRecord) => void;
}

const MEDIA_KINDS: ImportKind[] = ["video", "audio", "image"];

export default function ProjectPanel({ t, project, currentTime, onRowSelect }: Props) {
  const [name, setName] = useState("");
  const [projectName, setProjectName] = useState("");
  const [proposals, setProposals] = useState<Record<string, DataProposal[]>>({});
  const open = project.project;
  useEffect(() => {
    setProjectName(open?.file.name ?? "");
  }, [open?.dir, open?.file.name]);
  const saveProjectName = () => {
    const next = projectName.trim();
    if (!open || !next || next === open.file.name) return;
    void project.rename(next).catch(reportError);
  };
  const createProject = () => {
    void api
      .pickFolder()
      .then((dir) =>
        dir ? project.create(dir, name.trim() || basename(dir)) : Promise.resolve(),
      )
      .catch(reportError);
  };
  const openProject = () => {
    void api
      .pickFolder()
      .then((dir) => (dir ? project.open(dir) : Promise.resolve()))
      .catch(reportError);
  };
  const importMedia = (kind: "video" | "audio" | "image") => {
    void api
      .pickFile(kind)
      .then((src) => (src ? project.importMedia(src) : Promise.resolve()))
      .catch(reportError);
  };
  const attachData = (mediaId: string) => {
    void api
      .pickFile("json")
      .then((path) => (path ? project.attachData(mediaId, path) : Promise.resolve()))
      .catch(reportError);
  };
  const findData = (mediaId: string) => {
    void project
      .discoverData(mediaId)
      .then((found) => setProposals((cur) => ({ ...cur, [mediaId]: found })))
      .catch(reportError);
  };
  const acceptProposal = (mediaId: string, proposal: DataProposal) => {
    void project
      .attachData(mediaId, proposal.path)
      .then(() => setProposals((cur) => ({ ...cur, [mediaId]: [] })))
      .catch(reportError);
  };
  const copyToProject = (importId: string) => {
    void project.copyToProject(importId).catch(reportError);
  };
  const placeOnTimeline = (importId: string) => {
    void project.createClip(importId, currentTime).catch(reportError);
  };
  const renderNode = (record: ImportRecord) => {
    const kids = (open?.file.imports ?? []).filter((i) => i.parent === record.id);
    const media = MEDIA_KINDS.includes(record.kind);
    return (
      <div key={record.id} className="tree-node">
        <ItemRow
          draggable={media}
          onClick={(e) => {
            if (!isControlClick(e)) onRowSelect(record);
          }}
          onDragStart={(e) => {
            if (media) e.dataTransfer.setData("application/x-leet-import", record.id);
          }}
        >
          <span className="kind-label">{t(`project.kind_${record.kind}`)}</span>
          <span className="tree-name" title={record.origin}>
            {basename(record.origin)}
          </span>
          {media && (
            <span className="dim">
              {record.snapshot ? t("project.copied") : t("project.by_reference")}
            </span>
          )}
          {media && (
            <IconButton title={t("project.attach_data")} onClick={() => attachData(record.id)}>
              +
            </IconButton>
          )}
          {media && (
            <IconButton title={t("project.find_data")} onClick={() => findData(record.id)}>
              ?
            </IconButton>
          )}
          {media && (
            <IconButton title={t("project.place_on_timeline")} onClick={() => placeOnTimeline(record.id)}>
              ⇥
            </IconButton>
          )}
          {media && !record.snapshot && (
            <IconButton title={t("project.copy_to_project")} onClick={() => copyToProject(record.id)}>
              ⧉
            </IconButton>
          )}
        </ItemRow>
        {(proposals[record.id] ?? []).map((p) => (
          <ItemRow key={p.path} className="tree-proposal">
            <span className="kind-label">{t(`project.kind_${p.kind}`)}</span>
            <span className="dim" title={p.path}>
              {basename(p.path)}
            </span>
            <Button onClick={() => acceptProposal(record.id, p)}>{t("project.accept")}</Button>
          </ItemRow>
        ))}
        {kids.length > 0 && <div className="tree-children">{kids.map(renderNode)}</div>}
      </div>
    );
  };
  const projectActions = (
    <div className="row">
      <Button onClick={createProject}>{t("project.create")}</Button>
      <Button onClick={openProject}>{t("project.open")}</Button>
    </div>
  );
  return (
    <Panel>
      <PanelHead>
        {open ? (
          <TextInput
            aria-label={t("project.name_label")}
            value={projectName}
            onChange={(e) => setProjectName(e.target.value)}
            onBlur={saveProjectName}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
              if (e.key === "Escape") setProjectName(open.file.name);
            }}
          />
        ) : (
          <span>{t("project.title")}</span>
        )}
        {open && (
          <>
            <Button onClick={() => importMedia("video")}>{t("project.import_video")}</Button>
            <Button onClick={() => importMedia("audio")}>{t("project.import_audio")}</Button>
            <Button onClick={() => importMedia("image")}>{t("project.import_image")}</Button>
          </>
        )}
      </PanelHead>
      <PanelBody>
        {!open ? (
          <EmptyState>
            <div>{t("project.empty")}</div>
            <TextField
              label={t("project.name_label")}
              value={name}
              onChange={setName}
            />
            {projectActions}
          </EmptyState>
        ) : (
          <>
            {projectActions}
            <div className="tree">
              {(open.file.imports ?? [])
                .filter((i) => i.parent === null)
                .map(renderNode)}
            </div>
          </>
        )}
      </PanelBody>
    </Panel>
  );
}
