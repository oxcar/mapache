# The map: imagery, styles and settings

English · [Español](es/map.md)

The map displays your OSM data over background imagery using a map style
of your choice, with filters to hide clutter while you work.

## Background imagery

The **+** of **Imagery**, in **Layers**, opens **Add imagery**:
OpenStreetMap Carto and Esri World Imagery first, then the aerial photos
and maps covering the map center, ranked best first. The tabs filter them
by kind. You can stack multiple imagery layers, each with its own opacity.

- **Order**: hover over an imagery layer and use its up and down arrows
  to reorder it. To flip between two layers (such as older and newer
  aerial photos), run **Cycle imagery layers** from the command bar to
  move the top layer beneath the others.
- **Dimming OSM-based maps**: maps rendered from OSM (such as
  OpenStreetMap Carto) are automatically dimmed over areas where you
  have data downloaded so your edits stand out clearly (for a file
  without download areas, over the box its data spans); aerial photos
  are unaffected. Toggle this in **View → Dim OSM Maps Under the Data**
  (or the **View** tab), and adjust **Strength** in the **View** tab
  (10 to 90%, default 60%).
- **Offset**: when an imagery layer doesn't line up with GPS traces or
  existing data, click it to open its offset, up to 100 km each way.
  The meters are those on the ground where the offset was set, and the
  imagery stays shifted as much wherever you go on the map.
  Click the move button and drag the imagery on the map (your data stays
  put, and the right button still moves the map): `Enter` keeps it
  there, `Esc` puts it back. Or type the meters. The bookmark button
  saves the offset under a name, and lists the ones you saved for that
  imagery, the nearest first: an offset is only right around the place
  where it was measured, so none is applied by itself. The people button
  queries the Imagery Offset Database for offsets measured nearby by
  other mappers.
- **API keys**: Mapbox Satellite, Thunderforest, Bing Maps Aerial, and
  Azure Maps require your own key, configured in **Settings → Services →
  Imagery keys**.
- **Custom**: this tab of **Add imagery** keeps your own imagery (such as
  a drone orthophoto or municipal map). Add it from a tile or WMS URL with
  **From an address…**.
- **Sets**: if you map in several places, keep the imagery of each under a
  name. The bookmark button of **Imagery** saves the layers shown now, with
  their order, opacity and offset, and which are hidden. Click a set to use
  it in place of the imagery shown; point at it to update, rename or delete
  it.
- **Background at start** (**Settings → Map**): what Mapache opens with, one
  source or one of your sets. **Use the layers shown now** keeps the imagery
  in **Layers** as a set and opens with it. Imagery of one country leaves
  the rest of the world empty, so keep a world map under it.
- **Overzoom**: when you zoom in closer than an imagery layer provides
  tiles for, Mapache enlarges the closest available zoom level.

Only use imagery whose license allows tracing for OpenStreetMap.

## View and filters

The **View** tab (eye icon in the left panel) controls what appears on
the map:

- **Query filters**: hide or dim objects matching a tag query
  (`building`, `-name`, `modified`). While any filter is on, a filter
  icon in the top right corner of the map shows how many objects it
  leaves out;
  point at it to see which filters, click it to open **View**.
  Shift+F turns all filters off and shows everything, each kept as it
  is; press it again to turn them back on (or use **On** by
  **Filters**). While they are off, the icon is grey and crossed out.
- **Quick filters**: isolate common categories such as buildings, roads,
  **Only changes**, or **Only fixme**.
- **Levels**: hide specific building or underground levels (such as a
  subway network).
- **Map overlays**: toggle **Icons on points** (shown from zoom 17),
  one-way arrows, and the shading of undownloaded areas.
- **Way direction arrows**: a selected way displays arrows showing its
  drawn direction (the direction `forward` and `backward` refer to),
  even on two-way streets. One-way arrows indicate traffic direction.
- **Right-angle markers**: a selected closed way (such as a building or
  area) marks every exact 90° corner with a small square — as left by
  **Orthogonalize**, within the centimeter precision of OSM coordinates.
  Turn this off in **View** with **Show right angles of the selected
  way**.
- **Directional points**: a point with a direction tag (`direction`,
  `camera:direction`, `light:direction`…) shows a cone under its icon
  (or a fan for ranges such as `0-90`). For a stop sign tagged
  `direction=forward` on a road, the sign applies to traffic traveling
  in the way's drawn direction, so its cone faces oncoming traffic (back
  along the way; `backward` faces the opposite direction). To set a
  direction, use the compass in the right panel (click or drag; hold
  `⇧` for 45° steps) or click the crosshair button and then click on the
  map where the point faces.

**View → Wireframe** (`W`) toggles bare geometry view on and off. When zoomed
out over a lot of data, small features are hidden for clarity, with a
note at the bottom left listing what is omitted: in a big city,
buildings first, then footpaths, then minor streets. A town, a long
route or a few objects in
[focus mode](editing.md#focus-mode-and-history) are drawn whole at every
zoom level. Points remain visible in sparse areas so quiet neighborhoods
don't look empty.

Zoomed in, the Dark and Light styles draw a bridge over what it crosses,
with an edge along each side, and a tunnel faded and dashed. A bridge
drawn with its lanes has a shadow instead of the edge. Retaining walls,
city walls, kerbs, cliffs, earth banks, embankments and weirs have ticks on
their low side, the right of the way's direction: if they are on the wrong
side, reverse the way.

![The View tab: what the map shows, icons by kind, levels and quick filters](images/map-view-tab.jpg)

## Styles and settings

Open **Settings** with `Ctrl+,` / `⌘,`. The box over its sections finds a
setting by name and opens its page:

- **General** (**Settings → General**): switch between dark and light
  themes, change the interface language or
  [translate it](#translating-mapache), and toggle the
  blue hint banner at the top of the map that explains what each click
  does during drawing, building mode, or module tools.
- **Keyboard and mouse** (**Settings → Keyboard and mouse**): configure
  empty-map drag and two-finger trackpad gestures, customize any
  shortcut (click a binding and press the new key), or switch **Shortcuts
  like** between Mapache and JOSM.
- **Services** (**Settings → Services**): manage your OSM accounts,
  Overpass instance, and imagery API keys.
- **Map style and point icons** (**Settings → Map**): pick the base map
  style (Dark, Light, Wireframe, or a MapCSS file of yours with
  **Replace with a file…**, which changes the whole style; with **None**, only
  the style layers are drawn, and the rest as thin plain lines), choose the
  **Background at start**, and configure **Point icons** to override or
  hide icons for specific point queries.
- **JOSM map paint styles** (**Settings → Map → Get JOSM styles…**):
  install JOSM map paint styles on top of the active style; toggle and
  reorder them under **Style layers**.
- **Your own styles** (**Settings → Map → Add a style file…**): draw a
  style of yours over the active one, as another of the **Style
  layers**. Pick a `.mapcss` file, or a `.zip` with the style and its
  images. Mapache keeps a copy, so the layer stays if you move or delete
  the file, and reads the file again each time you save it: edit a style
  and see it on the map. Adding the same file again updates its layer.
- **Multipolygons in a style**: `area` and `relation` rules also draw the
  outline of a multipolygon whose rings have no tags of their own (`color`,
  `width`…). Without a line, the rings have the color of its fill, as a closed
  way does. A rule for the
  members (`relation[landuse] > way`) goes first.

## Translating Mapache

You can translate Mapache's interface, or correct it, in Mapache itself:
**Help → Translate Mapache…** (also in **Settings → General**, or search for
it with `Ctrl+K` / `⌘K`). Choose the language, and write.

- **What you write is used at once**, so you see how it looks and whether it
  fits.
- **Only what is on screen, or was just before**, lists the texts you are
  looking at. Open a menu, a panel or a window, or point at a button for its
  tip, and come back: its texts are the first ones. On macOS the menu bar at
  the top of the screen isn't read, so search for its texts. Without this
  option you have all of Mapache's texts, the shortest first.
- **Untranslated**, **Yours** and **All texts** choose which are listed. A
  translation that is there already can be corrected too, and the arrow beside
  it takes yours out.
- **The buttons beside a text** copy the English, to use it in another program,
  or put it in the translation, to start from it (only while there is none). It
  counts as your translation from then on, so change it or take it out before
  you send them.
- `Tab` goes to the next text and `Shift+Tab` to the one before.
- **Keep what is in braces** (`{name}`, `{n}`) as it is: Mapache puts a value
  there. A text with a number has a field for each form your language has, with
  the numbers that take it. If something is missing, it says so, and the text
  isn't used until it is right.

Your translations are kept with Mapache's settings, and updates leave them as
they are. **Send…** shares them, so that everyone has them in a later version:
it copies them and opens a page of GitHub in your browser, where you paste them
and send it. You need a GitHub account, and what you send is public. **Save as
a file…** keeps them in one instead. With a lot of texts, too many to paste,
**Send…** saves the file itself, for you to drag into the page.

The names of presets and their fields come from the
[iD editor's translations](https://github.com/openstreetmap/id-tagging-schema),
not from here. If your language isn't in the list,
[ask for it](../../CONTRIBUTING.md#translations).
