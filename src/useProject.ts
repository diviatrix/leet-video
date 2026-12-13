import { useCallback, useState } from "react";
import { api } from "./api";
import type { DataProposal, ProjectFile } from "./types";

export interface OpenProject {
  dir: string;
  file: ProjectFile;
}

export interface ProjectApi {
  project: OpenProject | null;
  create: (path: string, name: string) => Promise<void>;
  open: (path: string) => Promise<void>;
  importMedia: (source: string) => Promise<void>;
  attachData: (mediaId: string, path: string) => Promise<void>;
  discoverData: (mediaId: string) => Promise<DataProposal[]>;
  copyToProject: (importId: string) => Promise<void>;
  loadImportData: (id: string) => Promise<unknown>;
}

export function useProject(): ProjectApi {
  const [project, setProject] = useState<OpenProject | null>(null);
  const open = useCallback((path: string) => {
    return api.projectOpen(path).then((file) => {
      setProject({ dir: path, file });
    });
  }, []);
  const create = useCallback((path: string, name: string) => {
    return api.projectCreate(path, name).then((file) => {
      setProject({ dir: path, file });
    });
  }, []);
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
  return {
    project,
    create,
    open,
    importMedia,
    attachData,
    discoverData,
    copyToProject,
    loadImportData,
  };
}
