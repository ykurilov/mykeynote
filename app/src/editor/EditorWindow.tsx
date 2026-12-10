// Главное окно редактора, раскладка Keynote: лента слайдов слева на всю
// высоту окна (под кнопками окна), справа — шапка, под ней слайд и инспектор.
import { useDocument } from "../core/store";
import { useAutoplayOnOpen } from "../show/autoplay";
import { useEditor } from "./editorState";
import "./editor.css";
import { navigatorThumb } from "./logic/navigatorWidth";
import { useNavigatorView } from "./navigatorView";
import { useLightTableOn } from "./lightTableView";
import { useOutlineOn } from "./outlineView";
import { OutlineNavigator } from "./ui/OutlineNavigator";
import { LightTable } from "./ui/LightTable";
import { Inspector } from "./ui/Inspector";
import { GoToSlideHost } from "./ui/GoToSlide";
import { ReplaceFontsHost } from "./ui/ReplaceFonts";
import { ShortcutsHost } from "./ui/Shortcuts";
import { ThemeChooserHost } from "./ui/ThemeChooser";
import { VersionBrowserHost } from "./ui/VersionBrowser";
import { LayoutBar, LayoutDialog } from "./ui/LayoutMode";
import { SlideCanvas } from "./ui/SlideCanvas";
import { NavigatorResizer } from "./ui/NavigatorResizer";
import { NotesPane } from "./ui/NotesPane";
import { ObjectListPane } from "./ui/ObjectListPane";
import { RecordAudioPanelHost } from "./ui/RecordAudioPanel";
import { MediaTranscodeModalHost } from "./ui/MediaTranscodeModal";
import { WebVideoModalHost } from "./ui/WebVideoModal";
import { SettingsModalHost } from "../prefs/SettingsModal";
import { SlideNavigator } from "./ui/SlideNavigator";
import { Toolbar } from "./ui/Toolbar";
import { ToolbarCustomizer } from "./ui/ToolbarCustomizer";
import { useNarrowInspector } from "./ui/useNarrowInspector";
import { fullscreenBand, useWindowFullscreen } from "./windowFullscreen";
import { useNavigatorMaterial } from "./navigatorMaterial";
import { isPreview } from "../core/preview";

export function EditorWindow() {
  const { error, clearError, layoutMode, presentation } = useDocument();
  const { width: navigatorWidth, hidden } = useNavigatorView();
  const toolbarHidden = useEditor((e) => e.toolbarHidden);
  const { fullscreen, cover } = useWindowFullscreen();
  const band = fullscreenBand({ fullscreen, cover, toolbarHidden });
  const lightTable = useLightTableOn();
  const outline = useOutlineOn() && !lightTable;
  // Световой стол занимает место ленты и слайда; инспектор остаётся справа.
  const navigatorVisible = !hidden && !lightTable;
  const size = presentation?.slideSize;
  const aspect = size && size.height > 0 ? size.width / size.height : 16 / 9;
  const thumb = navigatorThumb(navigatorWidth, aspect);
  const navigatorVars = {
    "--nav-w": `${navigatorWidth}px`,
    "--nav-thumb-w": `${thumb.width}px`,
    "--nav-thumb-h": `${thumb.height}px`,
    "--nav-aspect": aspect,
    "--band-toolbar-shift": `${band.toolbarShift}px`,
    "--band-navigator-clip": `${band.navigatorClip}px`,
    "--band-workspace-clip": `${band.workspaceClip}px`,
  } as React.CSSProperties;
  useNavigatorMaterial(navigatorVisible ? navigatorWidth : 0);
  useAutoplayOnOpen();
  useNarrowInspector();

  return (
    <div className={`editor ${isPreview ? "editor--preview" : ""} ${navigatorVisible ? "editor--with-navigator" : ""} ${toolbarHidden ? "editor--toolbar-hidden" : ""} ${fullscreen ? "editor--fullscreen" : ""} ${band.navigatorClip > 0 ? "editor--band" : ""}`} style={navigatorVars}>
      {navigatorVisible ? outline ? <OutlineNavigator /> : <SlideNavigator /> : null}
      {navigatorVisible ? <NavigatorResizer /> : null}
      <div className="editor__main">
      <Toolbar />
      {error ? (
        <div className="error" role="alert">
          <span>{error}</span>
          <button className="error__close" onClick={clearError} aria-label="Закрыть сообщение">
            ✕
          </button>
        </div>
      ) : null}
      <div className="workspace">
        {lightTable ? (
          <LightTable />
        ) : (
          <>
            <ObjectListPane />
            <div className="workspace__canvas">
              <SlideCanvas />
              <NotesPane />
              {layoutMode ? <LayoutBar /> : null}
              <RecordAudioPanelHost />
            </div>
          </>
        )}
        <Inspector />
      </div>
      </div>
      <ToolbarCustomizer />
      <LayoutDialog />
      <GoToSlideHost />
      <ReplaceFontsHost />
      <ShortcutsHost />
      <ThemeChooserHost />
      <MediaTranscodeModalHost />
      <WebVideoModalHost />
      <SettingsModalHost />
      {isPreview ? null : <VersionBrowserHost />}
    </div>
  );
}
