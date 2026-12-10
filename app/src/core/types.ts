// Типы ядра. Файлы в ../bindings генерирует ts-rs из Rust (`cargo test`),
// руками их не править.
export type { Presentation } from "../bindings/Presentation";
export type { Slide } from "../bindings/Slide";
export type { SlideObject } from "../bindings/SlideObject";
export type { SlideId } from "../bindings/SlideId";
export type { ObjectId } from "../bindings/ObjectId";
export type { LayoutId } from "../bindings/LayoutId";
export type { MediaInfo } from "../bindings/MediaInfo";
export type { Command } from "../bindings/Command";
export type { CommandResult } from "../bindings/CommandResult";
export type { DocId } from "../bindings/DocId";
export type { DocumentSummary } from "../bindings/DocumentSummary";
export type { WorkspaceEvent } from "../bindings/WorkspaceEvent";
export type { HistoryState } from "../bindings/HistoryState";
export type { CoreErrorPayload } from "./errors";
