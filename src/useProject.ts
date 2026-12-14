import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { expectArray, reportError } from "./errors";
import type {
  ClipPatch,
  DataProposal,
  ImportKind,
  ImportRecord,
  Marker,
  ProjectFile,
  SubsGenerateDto,
  SubsMode,
  TranscriptDeleteDto,
  TranscriptFile,
  V2Clip,
  V2Timeline,
} from "./types";

export interface OpenProject {
  dir: string;
  file: ProjectFile;
}

export const DATA_KINDS: ImportKind[] = ["tracking", "transcript", "highlights"];

export const linkedDataImports = (imports: ImportRecord[], mediaId: string): ImportRecord[] =>
  imports.filter((i) => i.parent === mediaId && DATA_KINDS.includes(i.kind));

export const mediaSourcePath = (record: ImportRecord, projectDir: string): string =>
  record.snapshot ? `${projectDir}/${record.snapshot}` : record.origin;

export const findClip = (timeline: V2Timeline | null, id: string | null): V2Clip | null => {
  if (!timeline || !id) return null;
  for (const track of timeline.tracks ?? []) {
    const found = (track.clips ?? []).find((c) => c.id === id);
    if (found) return found;
  }
  return null;
};

export interface ProjectApi {
  project: OpenProject | null;
  timeline: V2Timeline | null;
  infoMarkers: Record<string, Marker[]>;
  create: (path: string, name: string) => Promise<void>;
  open: (path: string) => Promise<void>;
  importMedia: (source: string) => Promise<void>;
  attachData: (mediaId: string, path: string) => Promise<void>;
  discoverData: (mediaId: string) => Promise<DataProposal[]>;
  copyToProject: (importId: string) => Promise<void>;
  loadImportData: (id: string) => Promise<unknown>;
  createClip: (importId: string, start: number) => Promise<void>;
  moveClip: (clipId: string, start: number) => Promise<void>;
  setClipWindow: (clipId: string, start: number, inT: number, outT: number) => Promise<void>;
  patchClip: (clipId: string, patch: ClipPatch) => Promise<void>;
  deleteClip: (clipId: string) => Promise<void>;
  splitClip: (clipId: string, at: number, suffix: string) => Promise<void>;
  extractAudio: (clipId: string) => Promise<void>;
  removeRange: (start: number, end: number) => Promise<void>;
  transcribeMedia: (mediaId: string, language: string, resume: boolean) => Promise<string>;
  patchPhrase: (dataId: string, segmentId: number, text: string) => Promise<TranscriptFile>;
  deletePhrase: (
    dataId: string,
    segmentId: number,
    cutVideo: boolean,
  ) => Promise<TranscriptDeleteDto>;
  subsGenerate: (clipIds: string[], mode: SubsMode | null) => Promise<SubsGenerateDto>;
}

export function useProject(): ProjectApi {
  const [project, setProject] = useState<OpenProject | null>(null);
  const [timeline, setTimeline] = useState<V2Timeline | null>(null);
  const [infoMarkers, setInfoMarkers] = useState<Record<string, Marker[]>>({});
  const loadTimeline = useCallback((dir: string) => {
    setTimeline(null);
    setInfoMarkers({});
    return api
      .timelineLoad(dir)
      .then((tl) => setTimeline(tl))
      .catch(reportError);
  }, []);
  const open = useCallback(
    (path: string) => {
      return api.projectOpen(path).then((file) => {
        setProject({ dir: path, file });
        return loadTimeline(path);
      });
    },
    [loadTimeline],
  );
  const create = useCallback(
    (path: string, name: string) => {
      return api.projectCreate(path, name).then((file) => {
        setProject({ dir: path, file });
        return loadTimeline(path);
      });
    },
    [loadTimeline],
  );
  const reload = useCallback(() => {
    if (!project) return Promise.resolve();
    return api.projectOpen(project.dir).then((file) => {
      setProject({ dir: project.dir, file });
    });
  }, [project]);
  const importMedia = useCallback(
    (source: string) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.importMedia(project.dir, source).then(() => reload());
    },
    [project, reload],
  );
  const attachData = useCallback(
    (mediaId: string, path: string) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.importData(project.dir, mediaId, path).then(() => reload());
    },
    [project, reload],
  );
  const discoverData = useCallback(
    (mediaId: string) => {
      if (!project) return Promise.reject<DataProposal[]>(new Error("no project open"));
      return api.discoverData(project.dir, mediaId);
    },
    [project],
  );
  const copyToProject = useCallback(
    (importId: string) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.copyToProject(project.dir, importId).then(() => reload());
    },
    [project, reload],
  );
  const loadImportData = useCallback(
    (id: string) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.loadImportData(project.dir, id);
    },
    [project],
  );
  const createClip = useCallback(
    (importId: string, start: number) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.clipCreate(project.dir, importId, start).then((tl) => setTimeline(tl));
    },
    [project],
  );
  const moveClip = useCallback(
    (clipId: string, start: number) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.clipMove(project.dir, clipId, start).then((tl) => setTimeline(tl));
    },
    [project],
  );
  const setClipWindow = useCallback(
    (clipId: string, start: number, inT: number, outT: number) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.clipSetWindow(project.dir, clipId, start, inT, outT).then((tl) => setTimeline(tl));
    },
    [project],
  );
  const patchClip = useCallback(
    (clipId: string, patch: ClipPatch) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.clipPatch(project.dir, clipId, patch).then((tl) => setTimeline(tl));
    },
    [project],
  );
  const deleteClip = useCallback(
    (clipId: string) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.clipDelete(project.dir, clipId).then((tl) => setTimeline(tl));
    },
    [project],
  );
  const splitClip = useCallback(
    (clipId: string, at: number, suffix: string) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.clipSplit(project.dir, clipId, at, suffix).then((tl) => setTimeline(tl));
    },
    [project],
  );
  const extractAudio = useCallback(
    (clipId: string) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.clipExtractAudio(project.dir, clipId).then((dto) => {
        setTimeline(dto.timeline);
        return reload().then(() => undefined);
      });
    },
    [project, reload],
  );
  const removeRange = useCallback(
    (start: number, end: number) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.clipRemoveRange(project.dir, start, end).then((tl) => setTimeline(tl));
    },
    [project],
  );
  const transcribeMedia = useCallback(
    (mediaId: string, language: string, resume: boolean) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.transcribeMedia(project.dir, mediaId, language, resume).then((id) =>
        reload().then(() => id),
      );
    },
    [project, reload],
  );
  const patchPhrase = useCallback(
    (dataId: string, segmentId: number, text: string) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.transcriptPatchPhrase(project.dir, dataId, segmentId, text);
    },
    [project],
  );
  const deletePhrase = useCallback(
    (dataId: string, segmentId: number, cutVideo: boolean) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.transcriptDeletePhrase(project.dir, dataId, segmentId, cutVideo).then((dto) => {
        setTimeline(dto.timeline);
        return dto;
      });
    },
    [project],
  );
  const subsGenerate = useCallback(
    (clipIds: string[], mode: SubsMode | null) => {
      if (!project) return Promise.reject(new Error("no project open"));
      return api.subsGenerate(project.dir, clipIds, mode).then((dto) => {
        setTimeline(dto.timeline);
        return dto;
      });
    },
    [project],
  );
  useEffect(() => {
    if (!project || !timeline) {
      setInfoMarkers({});
      return;
    }
    const imports = project.file.imports;
    const ids = [
      ...new Set(
        (timeline.tracks ?? [])
          .flatMap((track) => (track.clips ?? []).map((clip) => clip.import))
          .filter((id): id is string => !!id),
      ),
    ];
    let alive = true;
    const loaded: Record<string, Marker[]> = {};
    Promise.all(
      ids.map((mediaId) =>
        Promise.all(
          imports
            .filter((i) => i.parent === mediaId && i.kind === "tracking")
            .map((kid) => api.loadImportData(project.dir, kid.id)),
        ).then((datas) => {
          const marks = datas.flatMap((data) =>
            expectArray<Marker>((data as { markers?: unknown }).markers),
          );
          if (marks.length > 0) loaded[mediaId] = marks;
        }),
      ),
    )
      .then(() => {
        if (alive) setInfoMarkers(loaded);
      })
      .catch(reportError);
    return () => {
      alive = false;
    };
  }, [project, timeline]);
  return {
    project,
    timeline,
    infoMarkers,
    create,
    open,
    importMedia,
    attachData,
    discoverData,
    copyToProject,
    loadImportData,
    createClip,
    moveClip,
    setClipWindow,
    patchClip,
    deleteClip,
    splitClip,
    extractAudio,
    removeRange,
    transcribeMedia,
    patchPhrase,
    deletePhrase,
    subsGenerate,
  };
}
