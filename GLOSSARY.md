# PudduScroll

PudduScroll is a desktop Instagram carousel composer built around a continuous horizontal strip of canvases.

## Language

**Carousel**:
A multi-slide project containing a **Strip** of **Canvases**, placed **Frames**, photos, crops, and imported tray images.
_Avoid_: Project, document, post

**Template**:
A reusable empty layout (ratio, **Canvas** count, and **Frames**) without photos, used to create new **Carousels**.

**Strip**:
The continuous horizontal row of **Canvases** on which **Frames** are placed and can cross boundaries.

**Canvas**:
A single rectangular page within the **Strip** whose bounds define one exported **Slide**.
_Avoid_: Page, artboard

**Active Canvas**:
The single selected **Canvas** in the **Strip** that receives left/right **Canvas** insertion, new **Frame**, and remove actions.
_Avoid_: Current page, selected slide

**Slide**:
The single exported image produced by clipping the **Strip** to one **Canvas**.

**Editor Field**:
The dark surrounding workspace around the **Strip** where **Frames** can extend and where panning can start.
_Avoid_: Background, empty space, canvas background

**Frame**:
A positioned, resizable, rotatable container on the **Strip** that holds one photo and occupies one **Layer**.

**Layer**:
The front-to-back stacking position of a **Frame** on the **Strip**.
_Avoid_: Level, z-index

**Right Rail**:
The fixed right-hand inspector panel holding Canvas, Photo, Crop, Snapshots, and **Layers** controls.

**Home Library**:
The start screen holding the user's **Templates** and **Carousels**.
_Avoid_: Library (when ambiguous with **Photo Library**)

**Photo Library**:
The collapsible, resizable left-hand sidebar in the editor (labeled "Library" in the UI) holding imported photos for the current **Carousel**, ready to be dragged onto **Frames**, **Canvases**, or the **Editor Field**.
_Avoid_: Tray, asset drawer, left sidebar
