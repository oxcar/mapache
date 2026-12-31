# El mapa: imágenes, estilos y ajustes

[English](../map.md) · Español

El mapa muestra tus datos de OSM sobre imágenes de fondo, con el estilo
que elijas y con filtros para ocultar lo que no necesitas mientras
editas.

## Imágenes de fondo

El **+** de **Imágenes**, en **Capas**, abre **Añadir imágenes**: primero
OpenStreetMap Carto y Esri World Imagery, y después las fotos aéreas y
mapas que cubren el centro del mapa, ordenados de mayor a menor calidad.
Las pestañas los filtran por tipo. Puedes apilar varias capas de imágenes,
cada una con su propia opacidad.

- **Orden**: pasa el puntero sobre una capa de imágenes y usa sus
  flechas para subirla o bajarla. Para alternar entre dos capas (por
  ejemplo, una ortofoto antigua y una reciente), ejecuta **Rotar las
  capas de imágenes** desde la paleta de comandos para pasar la superior
  debajo de las demás.
- **Atenuar mapas basados en OSM**: los mapas dibujados a partir de OSM
  (como OpenStreetMap Carto) se atenúan automáticamente sobre las zonas
  descargadas para que tus datos destaquen con claridad (en un archivo
  sin zonas descargadas, sobre el recuadro que abarcan sus datos); las
  fotos aéreas no se modifican. Desactívalo en **Vista → Atenuar los mapas de
  OSM bajo los datos** (o en la pestaña **Vista**), y ajusta
  **Intensidad** en la pestaña **Vista** (del 10 al 90 %, por defecto
  60 %).
- **Desfase**: si una imagen no coincide con las trazas GPS o con los
  datos existentes, haz clic en su capa para ver su desfase, de hasta
  100 km en cada sentido. Los metros son los del terreno donde se puso
  el desfase, y la imagen sigue igual de desplazada vayas donde vayas
  en el mapa. Pulsa el botón de mover y arrastra la imagen
  en el mapa (tus datos no se mueven, y el botón derecho sigue moviendo
  el mapa): `Intro` la deja ahí y `Esc` la devuelve a su sitio. También
  puedes escribir los metros. El botón del marcador guarda el desfase
  con un nombre y muestra los que has guardado para esas imágenes, el
  más cercano primero: un desfase solo vale alrededor del lugar donde se
  midió, así que ninguno se aplica solo. El botón de las personas
  consulta la base de datos de desfases (*Imagery Offset Database*) con
  ajustes medidos cerca por otros mapeadores.
- **Claves de API**: Mapbox Satellite, Thunderforest, Bing Maps Aerial y
  Azure Maps requieren tu propia clave, que se configura en **Ajustes →
  Servicios → Claves de imágenes**.
- **Personalizadas**: esta pestaña de **Añadir imágenes** guarda las tuyas
  (el vuelo de un dron o una ortofoto municipal). Añádelas por su dirección
  de teselas o WMS con **Desde una URL…**.
- **Conjuntos**: si mapeas en varios sitios, guarda las imágenes de cada uno
  con un nombre. El botón del marcador de **Imágenes** guarda las capas que
  se ven ahora, con su orden, opacidad y desplazamiento, y cuáles están
  ocultas. Haz clic en un conjunto para usarlo en lugar de las imágenes que
  se ven; pasa el puntero sobre él para actualizarlo, cambiarle el nombre o
  eliminarlo.
- **Fondo al abrir** (**Ajustes → Mapa**): con qué se abre Mapache, una sola
  imagen o uno de tus conjuntos. **Usar las capas que se ven ahora** guarda
  las imágenes de **Capas** como un conjunto y se abre con él. Las imágenes
  de un país dejan vacío el resto del mundo, así que deja debajo un mapa
  mundial.
- **Sobrezoom**: si te acercas más allá del último nivel de zoom de una
  capa, Mapache amplía el nivel de zoom más cercano disponible.

Usa únicamente imágenes cuya licencia permita calcar datos para
OpenStreetMap.

## Vista y filtros

En la pestaña **Vista** (el icono del ojo en el panel izquierdo)
controlas qué se muestra en el mapa:

- **Filtros por consulta**: ocultan o atenúan los objetos que coinciden
  con una consulta de etiquetas (`building`, `-name`, `modified`).
  Mientras haya algún filtro activo, un icono de filtro en la esquina
  superior derecha del mapa muestra cuántos objetos deja fuera; al pasar el puntero ves qué
  filtros son, y al hacer clic se abre **Vista**.
  Shift+F desactiva todos los filtros y muestra todo, sin perderlos;
  vuelve a pulsarlo para activarlos de nuevo (o usa **Activos** junto a
  **Filtros**). Mientras están desactivados, el icono se ve gris y
  tachado.
- **Filtros rápidos**: aíslan categorías habituales como edificios,
  calles, **Solo cambios** o **Solo fixme**.
- **Niveles**: permiten ocultar plantas o niveles subterráneos (como una
  red de metro).
- **Superposiciones**: activan o desactivan **Iconos en los puntos**
  (visibles desde el zoom 17), las flechas de sentido único y el
  sombreado de las zonas sin descargar.
- **Sentido de las vías**: una vía seleccionada muestra flechas en el
  sentido en que está dibujada (al que se refieren `forward` y
  `backward`), incluso en calles de doble sentido. Las flechas de
  sentido único indican el sentido del tráfico.
- **Marcas de ángulo recto**: una vía cerrada seleccionada (un edificio
  o un área) marca con un cuadradito cada esquina de exactamente 90°,
  como las deja **Ortogonalizar** (dentro de la precisión centimétrica
  de las coordenadas de OSM). Se desactiva en **Vista** con **Mostrar
  los ángulos rectos de la vía seleccionada**.
- **Puntos con dirección**: un punto con dirección (`direction`,
  `camera:direction`, `light:direction`…) muestra un cono bajo su icono
  (o un abanico en rangos como `0-90`). En una señal de stop etiquetada
  con `direction=forward` sobre una calle, la señal afecta al tráfico
  que circula en el sentido en que está dibujada la vía, así que su cono
  apunta hacia ese tráfico que se aproxima (en sentido contrario a la
  vía; `backward` apunta al lado opuesto). Para definirla, usa la
  brújula del panel derecho (haz clic o arrastra; mantén `Mayús` para
  saltos de 45°) o pulsa el botón de mira y haz clic en el mapa hacia
  donde mira el punto.

**Vista → Wireframe** (`W`) alterna entre la vista solo de geometría y el
estilo normal. Al alejar el mapa sobre muchos datos, los elementos
pequeños dejan de dibujarse para mantener la claridad, y un aviso abajo
a la izquierda indica qué se ha ocultado: en una ciudad grande, primero
los edificios, luego los caminos peatonales y después las calles
menores. Un pueblo, una ruta larga o unos pocos objetos en
[modo enfocado](editing.md#modo-enfocado-e-historial) se dibujan
completos a cualquier zoom. Los puntos siguen visibles en zonas poco
densas para que no parezcan vacías.

De cerca, los estilos Oscuro y Claro dibujan los puentes por encima de lo
que cruzan, con un borde a cada lado, y los túneles atenuados y con trazo
discontinuo. Un puente dibujado con sus carriles lleva una sombra en lugar
del borde. Los muros de contención, murallas, bordillos, acantilados,
taludes, terraplenes y presas de derivación llevan rayitas en su lado bajo,
a la derecha del sentido de la vía: si están en el lado equivocado,
invierte la vía.

![La pestaña Vista: qué se muestra en el mapa, iconos por tipo, niveles y filtros rápidos](images/map-view-tab.jpg)

## Estilos y ajustes

Abre **Ajustes** con `Ctrl+,` / `⌘,`. La caja sobre sus secciones busca
un ajuste por su nombre y abre su página:

- **General** (**Ajustes → General**): elige entre tema oscuro o claro,
  cambia el idioma de la interfaz o
  [tradúcela](#traducir-mapache) y activa o desactiva el
  aviso azul en la parte superior del mapa que indica qué hace cada clic
  al dibujar, en el modo edificios o al usar herramientas de un módulo.
- **Teclado y ratón** (**Ajustes → Teclado y ratón**): configura qué
  hace arrastrar en vacío o el gesto con dos dedos, personaliza
  cualquier atajo (haz clic en él y pulsa las teclas nuevas) o cambia
  **Atajos al estilo de** entre Mapache y JOSM.
- **Servicios** (**Ajustes → Servicios**): gestiona tus cuentas de OSM,
  la instancia de Overpass y tus claves de imágenes.
- **Estilo del mapa e iconos de puntos** (**Ajustes → Mapa**): elige el
  estilo base (Oscuro, Claro, Wireframe o un archivo MapCSS tuyo con
  **Sustituir por un archivo…**, que cambia todo el estilo; con **Ninguno**
  solo se dibujan las capas de estilo, y lo demás como líneas finas), el
  **Fondo al abrir** y configura **Iconos de puntos** para cambiar u ocultar
  el icono de determinados puntos.
- **Estilos de pintura de JOSM** (**Ajustes → Mapa → Obtener estilos de
  JOSM…**): instala estilos de JOSM sobre el estilo principal; actívalos
  y ordénalos en **Capas de estilo**.
- **Tus propios estilos** (**Ajustes → Mapa → Añadir un archivo de
  estilo…**): dibuja un estilo tuyo sobre el principal, como una más de
  las **Capas de estilo**. Elige un archivo `.mapcss`, o un `.zip` con el
  estilo y sus imágenes. Mapache guarda una copia, así que la capa sigue
  ahí si mueves o borras el archivo, y vuelve a leer el archivo cada vez
  que lo guardas: edita un estilo y míralo en el mapa. Si añades otra vez
  el mismo archivo, se actualiza su capa.
- **Multipolígonos en un estilo**: las reglas `area` y `relation` también
  dibujan el contorno de un multipolígono cuyos anillos no tienen etiquetas
  propias (`color`, `width`…). Sin una línea, los anillos llevan el color de su
  relleno, como las vías cerradas. Una regla para los miembros (`relation[landuse] > way`) va antes.

## Traducir Mapache

Puedes traducir la interfaz de Mapache, o corregirla, en el propio Mapache:
**Ayuda → Traducir Mapache…** (también en **Ajustes → General**, o búscalo con
`Ctrl+K` / `⌘K`). Elige el idioma y escribe.

- **Lo que escribes se usa al momento**, así que ves cómo queda y si cabe.
- **Solo lo que está en pantalla, o estaba hace un momento**, muestra los
  textos que estás viendo. Abre un menú, un panel o una ventana, o apunta a un
  botón para ver su ayuda, y vuelve: sus textos son los primeros. En macOS no
  se lee la barra de menús de arriba de la pantalla, así que busca sus textos.
  Sin esta opción tienes todos los textos de Mapache, los más cortos primero.
- **Sin traducir**, **Tuyos** y **Todos** eligen cuáles se muestran. También se
  puede corregir una traducción que ya está, y la flecha a su lado quita la
  tuya.
- **Los botones junto a un texto** copian el inglés, para usarlo en otro
  programa, o lo ponen en la traducción, para empezar con él (solo mientras no
  hay ninguna). Desde ese momento cuenta como traducción tuya, así que cámbialo
  o quítalo antes de enviarlas.
- `Tab` pasa al texto siguiente y `Mayús+Tab` al anterior.
- **Deja lo que está entre llaves** (`{name}`, `{n}`) como está: Mapache pone
  ahí un valor. Un texto con un número tiene un campo para cada forma de tu
  idioma, con los números que la llevan. Si falta algo, lo dice, y el texto no
  se usa hasta que está bien.

Tus traducciones se guardan con los ajustes de Mapache, y las actualizaciones
las dejan como están. **Enviar…** las comparte, para que todo el mundo las tenga
en una versión posterior: las copia y abre una página de GitHub en tu navegador,
donde las pegas y la envías. Necesitas una cuenta de GitHub, y lo que envías es
público. **Guardar en un archivo…** las deja en uno. Si son demasiadas para
pegarlas, **Enviar…** guarda él mismo el archivo, para que lo arrastres a la
página.

Los nombres de los preajustes y sus campos vienen de las
[traducciones del editor iD](https://github.com/openstreetmap/id-tagging-schema),
no de aquí. Si tu idioma no está en la lista,
[pídelo](../../../CONTRIBUTING.md#translations).
