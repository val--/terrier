# Giving orders

## Room tool

Room (B) lays out a whole room and the dwarves dig it (`crates/sim/src/sim/rooms.rs`; `room_layout.gd` `room_click`):

- A drag over its floor, on the level shown, lays it out. PgUp / PgDn (T / G) then set its height, 2 to 6 levels
  (`ROOM_HEIGHTS`; 2 at first: a free block over a dwarf's head), the level shown staying; Enter or the section's button orders it, a click does not; Esc or a
  right click drops it. The line at the foot says its size, the ground left over it, its ladder or stairs, or why it is refused.
- Refused: no level of ground left over it, a hole in its floor (a spiral that comes up through it is none: the room is dug round it, and it is its way in), all open already, no wall for its ladder, no place for its stairs, a block that
  cannot be dug.
- A dwarf digs no higher than his head. A room 3 high or more gets a ladder in one of its walls (`room_ladder`), which stays, or
  stairs (below): its floor's level and the ladder or stairs are dug first, then the levels from the top down, each once the one before is done
  (`RoomTurn`, saved with the order). Cancelling one of its blocks cancels what is left of the room.
- In 3D it is a box over all of it, seen through the ground, a line at each level. The section (`godot/section_view.gd`,
  under the mini-map while a room is laid out) shows the ground cut upright, along its longer side or its stairs
  (`TerrierSim.section`), as the colony knows it: sky, soil, tunnels, the room with a dwarf for scale, its ladder or stairs, how high it is and
  how much is left over it; a line on the mini-map shows where it cuts. What is dug up to 12 blocks before or behind the room (`ASIDE`) is
  dashed there with how far it is (`TerrierSim.dug_aside`, `aside.rs`): the room it is laid out beside went missing once past it.
- The game is paused while a room is laid out, from its first corner until it is ordered or dropped, or closed when it is ordered already (`main.gd` `_hold_time`, `_tell_pause`); Space does not
  resume it then, and it stays paused after when the player had paused it before.
- The section has depth: the ground is cut at the room's front, what stands at its back is paler behind it, and the room is seen into like a stage. Its floor rises
  to the wall at the back, where ladders are smaller and darker; one in the front wall is larger, before the room and seen through; those at the ends stand as far
  back as they are; a yellow square on the floor shows where each is reached from. A way out is held by its foot: over the floor to the back, to an
  end, or down to the front wall. The levels over the ceiling are not in perspective, so they match the numbers. A line under what is said of the room tells what
  the mouse does where it points, and names the wall.
- Far under the ground the section leaves out the levels of bare ground between the room and the open air over it, when its cells would be small: a torn band says how
  many (`_bare`, `_draw_bands`), and the levels on both sides keep their numbers. What is dug over the room, and where its ways out end, is always shown. A ladder goes on
  through the band; pulled up to it, it comes out over it at once. A room dragged up to it opens it. Tunnels behind the cut are seen darker in the ground. Shots:
  `--room-deep-only` (`shots/room_deep.gd`, `108*.png`), in no other run.
- Laid out, it is dragged where it should be, in 3D, on the map or in the section (up and down too there, the level shown following), and so is its
  ladder or its stairs, to any wall (`_room_press`, `_put_room`, `_put_access`). A room dug already is not moved. Shots:
  `--room-move-only` (`shots/room_move.gd`, `106*.png`), in no other run.
- The mouse shapes the room in its section: pull the ceiling or a side by its grip; the wheel raises or lowers it; slide the
  ladder or the stairs along the wall at the back, or into the wall at either end; Turn (R) looks a quarter further round, so each of
  the four walls comes to the back; three buttons choose a ladder, stairs or a spiral. The access goes to
  the nearest place that takes it (`RoomWish.at`). The kind and the height are kept for the next room, not the place.
- More ways out (`sim/more.rs`, `RoomWish::more`, up to 6): "+ Ladder" and "+ Stairs" under the section, dragged into it where they should be, or clicked for
  the first place there is clear of the others. A ladder stands in a wall, stairs lead straight away from it. Each is slid from wall to wall, in the section, in 3D or on the map, pulled
  up or down by the grip at its top (it stops where it comes out, or at what cannot be dug), and taken off with its cross, a right click, or dragged out of the
  section. The room's own ladder and its spiral are pulled up over the ceiling the same way (`RoomWish::up`); its own stairs go to its top level only.
  They are dug after the room, but the one by which dwarves first get to it, which is its way in. A room already dug is given more the same way. Shots:
  `--room-ways-only` (`shots/room_ways.gd`, `107*.png`), in no other run.
- Where a way out comes out (`sim/outlets.rs`, `Sim::outlets`): the first cell past it one walks on already. The section's "Out" line says what is there (outside and on
  what ground, in a room, in a tunnel, or that it stops in the ground); O or the button beside it takes the view there (`room_layout.gd` `_see_out`), to
  the next one, then back to the room. There a yellow square marks it, with an arrow the way one walks, the room is a faint box, and the square is dragged where it
  should come out: the foot follows, in the wall nearest it (`_put_outlet`). Ordered or dropped, the view goes back. The stairs tool has it too. Shots:
  `--room-out-only` (`shots/room_out.gd`, `118*.png`), in no other run.
- Stairs (`Access::Stairs`, `room_stairs`): one flight a level, straight along the room up to a door dug in its wall on the top level,
  on rock the room leaves under them; the room must be longer than it is high less one, and two wide. Left to themselves they go along a side,
  clear of the ways in. Refused when dwarves only get to the room from high up and not at their door (dug, they would be cut off). A flight is a block
  of its own (`Shape::Step`, order `OrderKind::Step`): a ramp a dwarf may also step on and off by the side, and carve from any side. In 3D it has four real steps
  (`mesher/props.rs` `add_steps`).
- A spiral (`Access::Spiral`, `crates/sim/src/sim/spiral.rs`): one piece, 2 by 2 cells round a central post, half a turn a level, clockwise going up. Each cell is
  a quarter of a turn, of fan-shaped steps (`Shape::Wind`, orders `OrderKind::Wind` and `OrderKind::BuildWind`; `mesher/props.rs` `spiral`), and leads to the next one only; a level's floor is
  stepped on at the foot of each turn. At its top a stone landing, level with the ground, covers the quarter of the well past the last
  step (drawn only, `mesher::add_wind`). It is laid out, moved and dug away whole: a dig on any of its cells takes all of it, from the top. In a room it goes through the ceiling, to the floor there is over it (or else the first
  level over the ceiling: nothing leads out of there yet); it starts in the middle, and a drag puts it elsewhere. A floor of 2 by 2 is a stairwell alone, 2 to 40
  levels (`WELL_HEIGHTS`) from the level shown up: its ends, then as many of its levels as can be, open on what is dug or outdoors beside them. The section draws it up to where it
  comes out. In 3D it shows whole in its room (`tall.rs`, `mesher::build_lids`); alone it is cut as the rock is.
- What is left of a ceiling where nobody gets any more is brought down from the floor (`OrderKind::BringDown`), and so is the whole of it when a dug room is
  raised by one level: nobody could stand over it.
- A room already dug is changed the same way: a click on its floor with the tool (the hover says "click to change it") lays it out as it
  stands (`Sim::room_at`, read from the blocks, so any room, however it was dug, `crates/sim/src/sim/dug.rs`), and its section makes it larger or gives it
  another access. `TerrierSim.check_room` answers `as_is` while nothing changes, and `laid`, the stones to lay (pale boxes; the line counts them, and says
  how many there are when that is too few).
- Dwarves build (`crates/sim/src/sim/build.rs`): a block (`OrderKind::Fill`) or a flight (`OrderKind::Build`) where a new access has no rock under it, one stone each.
  Who takes the order fetches the nearest free stone, loose or stacked, carries it there and lays it; taken off the job he puts it down. With no
  stone the order waits. The order they are laid in is tried on a copy of the world first, so that nobody is shut in (`Sim::laying_order`).
- The new access is there before the old one goes: its old ladder is walled up, or taken down when the room now goes round it (`OrderKind::TakeLadder`); its old
  stairs are dug away from their top, their door walled up when it led nowhere else. A spiral that is moved is dug away and the ceiling closed where it was. One of the old kind
  (3 by 3, quarter turns) stays, and is walked as before.
- Not yet: ladders that tire.
- A cavern nobody knew of that opens in a room or its stairs: the room is planned again on what is known now (`Sim::replan_rooms`, `Event::RoomReplanned`),
  stones making good what is missing, with the access asked for or else a ladder; the journal says so.
- A room nobody could get to, with every order done, takes a way in with it (`sim/way_in.rs`, `RoomPlan::way_in`): the shortest of a gallery
  from its floor and a ladder up to where dwarves walk (its own taken on up first), or stairs when the room has stairs. None when the way is ordered already;
  none found: it is ordered all the same, and waits. One that loses its way in while it is dug gets another.
  It is dragged to another wall as the room's ladder is, in 3D, on the map or in the section, and goes to the nearest place that leads out (`RoomWish::entry`).
  A room asked for with stairs that nobody gets to has one staircase, not one in it and another out of it (`check_room_with`): in a room 2 high, dug from its
  floor, the stairs out start at that floor and it has no others; in a higher one they go on from its own past the door, straight on where the ground lets them, and then the door is one more flight, with no landing (it keeps one where they turn, or where it gives on a tunnel or a room of its level)
  (`RoomPlan::stairs_joined`; up to `ASIDE` cells from where they are put), and are dragged as one with them (`stairs_go_on`).
  Along a wall it stays what it is, stairs or a ladder, at the nearest place that takes it; it becomes another only in a wall that takes none of its kind.
- A room ordered on another level than the shown one has its tag only, and its place outlined on the ground, dashed (`site_mark.gdshader`), while that is pointed at; its tag says how far its floor is.
- Each room ordered has a tag beside it, tied to its side, in both views and from any level (`room_tags.gd`, `Sim::rooms_ordered`): green, being dug and by how many;
  amber, waiting (a free dwarf, a stone, its way in); red, nobody can get there or nothing left can be done. With what is done of it, and in 3D its box.
- A click on the tag ("Change this room"), or on the room with the room tool, lays it out as ordered: change it, give it a way in or cancel it with the buttons
  under the section (`Sim::change_room`: what is dug stays). The line under the section's title says first whether it can be.
- One with no whole level of ground over it is told as too high before anything else in its way, with what would do
  (`Sim::room_that_fits`): "Too high: go down 4 levels", or how high it can be; the button under the section does it. One dug already is not moved.
- "Drop it" under the section gives up a room not ordered yet, as Esc and a right click do; "Close", for one ordered or dug, changes nothing.
- A ladder that goes on up through the ceiling stays when the room is made larger round it.
- Known limit: when a cavern takes its floor away, what is left of the room waits, its tag red; cancel it then, or fill the hole.
- Shots: `--room-orders-only` (`shots/room_orders.gd`, `104*.png`), in no other run.
- A room or a staircase begun (one of its orders done, or a block of it struck: `RoomWork::begun`, kept when it is changed or planned again) is cancelled only once the player says so,
  by its button or by the cancel tool (`_cancel_sure`, `TerrierSim.cancel_stops`): how much is done is told, the game waits, and Enter keeps it. One nobody has begun goes at once.
- Shots: `--rooms-only` (`shots/rooms.gd`, `99*.png`), `--room-stairs-only` (`shots/room_stairs.gd`, `100*.png`), `--room-spiral-only` (`shots/room_spiral.gd`, `101*.png`), `--room-change-only` (`shots/room_change.gd`, `102*.png`), in no other run.

A tall room shows whole from its floor's level (`crates/gd/src/tall.rs`): a roofed, known region 2 to 8 levels high
(`MOST`), of 4 cells or more, most of it standing on that level; a cavern too. The walls that face the camera rise to the
ceiling, those on its side stay cut, whichever way it turns. One opens (`view3d/shaders.rs` `raised`) on a
ladder alone, from foot to top. Pointed at over the shown level, it gives the floor at its foot, or for a ladder or stairs its own block. Its stairs show whole, with the rock
they stand on and their door. The dwarves up in
the room show too (`TerrierView.is_in_tall_room`). From its upper levels it shows the same, down to its floor, as bright and lit by the same
lamps and torches (`tall::sunk`): only the ground round it is cut higher, and a pale line on its walls goes on from that ground's contour, to tell
the height shown. Cut and darkened level by level, it was another room at each step. A block left to dig at its ceiling hides nothing under it.

## Tools in 3D

In the 3D view cut at the level, every tool works as on the map: the pointer gives a
cell of the shown level (`TerrierView.pick_level`), and hover, click, drag, R, the ladder's
PgDn / PgUp and the refusals are the map's own code on that cell (`pick_cell` in `lib.rs`).

- What the pointer gives (`slice::pointed_column`): a wall by its cut top; a floor or a ramp by
  itself; the side of a wall by the open cell at its foot. Seen tilted, the near
  wall hides the floor of a one-cell corridor and the far wall's side fills its opening: pointing
  there gives the corridor. Open space the colony does not know gives the rock it looks like.
- **Dig takes the block whose side is pointed at**, on the shown level or any under it in sight (`slice::pointed_side`,
  `TerrierView.picked_wall`): a hill's foot is dug from the level over it. Its order is given on its own level, and the view goes there,
  as in a tall room. A drag begun on a side goes on along that wall, on its levels. Before, a side gave the floor at its
  foot, which Dig refuses: only the top of a block could be taken, on its own level. Cancel takes a side the same way when its block has an
  order, and leaves the view where it is. Shots 132: `--wall-sides-only --world=128` (`shots/wall_sides.gd`).
- The hover is a box over the whole block, its edges seen through the ground (`main.gd` `_aim_box`), a flat tile on a floor, and with the room
  tool all of a room already dug; a tag by the pointer names it and its level (`_tell_aim`).
- Four angles, C going from one to the next (`camera_rig.gd` `ANGLES`): 35° over the ground, 45° (the default, `main.gd` `START_ANGLE`), 60°, and from above. From above
  the grid is turned as on the map, north up, so a rectangle of cells is one on screen; Q / E turn it
  by quarters, by eighths at the others. The angle glides and never changes on its own.
- The view has a slight perspective (`camera_rig.gd` `LENS`): what is farther down is drawn a little smaller, a dwarf three levels
  under the shown one about 7 % less at 18 m of view height. The zoom stays the height seen at the point looked at.
- A level step and a zoom step glide (`GLIDE_RATE`, `ZOOM_RATE`), and the cut's rim goes with the view, its walls growing or
  sinking to the new level (`main.gd` `_move_rim`, `TerrierView.set_rim`). Pointing goes by where the view is going, at once.
- Low walls, X lowering the level's walls and raising them back to full height, the default (`TerrierView.set_low_walls`,
  `walls.rs`): the whole shown level, walls, hills and slopes alike, is drawn at 0.3 of its height
  (`walls::LOW_WALL`), so it hides little of the floors behind. Nothing is meshed again: the cut's shaders
  squash it (`view3d/shaders.rs` `drawn`), and what stands on it or points at it goes by the same rule
  (`walls::Cut`: `drawn_height` and the ray's `raycast`). Ladders of the level and
  trees stand whole, so does a dwarf. (Cut low round the dug cells only, before, the level had two
  heights, and steps between them.) An order on the shown level is its whole block: its top, and its sides seen through
  the rock, fainter (`order_block.gdshader`, `order_markers.gd` `_join_marker`); a slab on the top read as digging the ceiling alone. The floor of a one-cell corridor in sight, measured by `shots/tools_3d.gd`:

  | Angle | Full walls | Low walls |
  |---|---|---|
  | 35° | 0 % | 80 % |
  | 45° | 20 % | 80 % |
  | 60° | 60 % | 80 % |
  | from above | 100 % | 100 % |

- The angle and the walls last chosen are kept for the next game (`main.gd` `VIEW_FILE`). The shots
  and benches (but `--bench-play`) start at 35° with full walls, as they were made.
- The felling tool gives the tree the pointer meets, by its trunk or its crown
  (`slice::pointed_tree`).
- A drag follows the pointer at the height its rectangle is drawn at (`pick_level_at`), so its
  corner stays under the pointer over walls and lower ground.
- The line under the level says what is pointed at, as the map's level line does. A press stops the
  follow mode, so the view stays where the order is given.
- Shots: `--tools-3d-only` (`shots/tools_3d.gd`, `74*.png`, in no other run): at the four
  angles (`75*.png`) and from the four turns of the camera the cells in sight give what the map gives,
  then each tool is used by real clicks and
  drags, a ladder and a corridor dug underground. The cells and the corridor are checked again with
  low walls (`77*.png`).

## Levels and the order tools

In 3D the whole world shows by default. A tool or L cuts it at the shared level: level `l` shows what a
dwarf standing at height `l` sees, as on the map. Everything above the level is gone (terrain,
ramps, boulders, dig markers, the dwarf when he is higher; trees greyed, below), the blocks the level cuts
(those at height `l`) are capped with a dark top (below), and the floor (height `l - 1`) and
anything lower shows (darkened by depth).
The view goes to the level's height on every change. PgUp / PgDn (T / G) step it, and the column of the ground under the pointer
stays under it (`main.gd` `_hold_column`, `camera_rig.gd` `hold`); with the pointer over the HUD or off the ground the view only glides. Shots: `--level-hold-only`
(`shots/level_hold.gd`, `105*.png`), in no other run. In the whole
world the first press only turns the cut on at the current level. In follow mode (F) the level
follows the dwarf; changing it by hand turns follow off.

- The wall of a room several levels high shows whole behind it, and Dig takes any block of it, whatever the level shown: the one pointed at lights up on
  the wall's side, a click orders it, a drag a rectangle of it over as many levels as it covers; dragged off the wall, it goes on flat, on the level it began on.
  The view then goes to the level of what was ordered (`_go_to`), up or down, so that the way on from it is on that level too. What a wall hides of a
  drag shows through it, fainter. An order in rock over the shown level does not show: it would look given on that level.
  Cancel takes its orders the same way (`tall.rs` `pointed_wall`, `order_markers.gd` `_lay_on_wall`). A block out of a dwarf's reach waits, as any.
- The rock and the walls before a tunnel or a room stay whole, from wherever the camera is: opened on what is behind, they looked split, notched or holed, and the holes
  moved with the view. The contour tells the way, dwarves and stones behind show through hatched (`xray.gd`), and X lowers the walls.
  That rock is pointed at and dug as before. Shots of both: `--tall-walls-only` (`shots/tall_walls.gd`, `112*.png`), in no other run.
- The planning view (`planning.gd`), the 3D view while the room tool or the stairs tool is held: all the colony at once, the land as it is round a pit open on what is dug
  and on the room laid out. It opens where the player looks, the view staying over that place: the pit holds all that is dug when that is near, and is open round that place alone when it is far, until the view comes back over it. It opens on a level a room fits in under the ground; the room laid out keeps clear of the section; the right button dragged goes round it at any angle (Q / E and C still turn by steps), the wheel zooms,
  WASD or the middle button pans. PgUp / PgDn choose the storey the room is drawn on (a grid on its floor, a band of light round the pit), then the room's
  height. X leaves out what is dug over it, but for its outline. A click on a room dug opens it, whatever its level. P puts it off or on, kept from game
  to game. With nothing laid out, Esc or the "Close" button beside the level line puts the room tool down, for the tool and the view there were before (Esc drops a drag first); L leaves it for the level cut, another tool too, the camera back where it was. The room's section stays beside it, and the game is paused while a room is laid out, as before.
  Loose stones, and what lies on the land, are not drawn there, nor trees and boulders, nor their shadows; the land itself is dark and nearly grey, with a pale line where the pit opens in it, so that the eye goes to what is dug. The land is opened by the model's shader
  (`MODEL_ONLY`, `sees_pit`; `pit.rs` is the same test in Rust), the far walls and the bottom are a mesh of their own. A room laid out is shaped there by its grips (`room_grips.gd`, pulled by `_pull_grip` in room_layout.gd): its sides, its ceiling, its level, the top of each way out, and two pills dragged to a wall for one more. The cross on the way in it is given takes that off (`_drop_entry`): it is refused until a ladder or stairs added lead to it, or an access is chosen again. Where each way out comes out is marked and written beside it (`_arrivals`): green, with the outline of the room it joins; red when it stops in the ground. Beside it a card (`room_card.gd`) says its size, the ground left over it, whether it can be and what it takes, and has its access and the buttons that order it, make it fit, drop it or cancel it, as the section does, which stays; a pale dwarf stands in it for scale (`room_ghost.gd`). Stairs have the card too, without the access, in place of their tag. The line at the bottom then says only what the card does not (`_beside_card`). The grips written on stay over the tool bar (`lowest`), and the view brings what is laid out over it too. The nearest room over what is drawn and the nearest under it, dug or ordered, are marked in dashes on its floor, from the pointer on (`planning.gd` `_find_guides`): a side in line with one of theirs is a whole green line. Cards, tags, grips, the section's buttons and the questions asked (`HudStyle.dress_dialog`) are plates, edged in the colour of what they say. Shots: `--room-card-only` (`shots/room_card.gd`, `124*.png`), in no other run. Shots: `--room-grips-only` (`shots/room_grips.gd`, `120*.png`), in no other run. Shots: `--planning-only` (`shots/planning.gd`, `119*.png`), in no other
  run; the other shots and the benches use the room tool in the level cut (`plan_rooms`).
  Stairs are laid out there too: a click on a room dug starts them on its floor, whatever the level shown, elsewhere on the storey. Three grips: their end, pulled
  up or down, all of them up or down, and Turn; dragged, they move. A click in ground nothing is dug in brings them down to the level shown from the surface over it
  (`TerrierSim.stairs_down_to`). A room they lead to is outlined in green and told. The level stays on the ground with the stairs tool, which
  starts there, and goes under it with the room tool (`_sink_level`). Shots: `--stairs-plan-only` (`shots/stairs_plan.gd`, `123*.png`), in no other run.
- The colony as a model (0 over the whole world; 0 again goes back outdoors, a tool to the level cut): all that is dug or known under the ground at
  once, its rooms, stairs and caverns, with who is in them, under the lie of the land as dark blue glass, which never veils them. No tree nor grass shows. A
  room under another is darker, a level at a time, and a pale line ends each floor before the camera and each wall at its top. It draws the same chunks
  (`TerrierView::set_model`, `view3d/shaders.rs` `MODEL_ONLY`: only the sides that face a cell of a 3D texture, `update_model`), the glass a second pass
  (`GLASS_SHADER`). To look only. Shots: `--model-only` (`shots/model.gd`, `111*.png`), in no other run.
- Trees are not cut (`mesher::tree_clip`, `TerrierView.tree_clip`, `tree.gdshader`): a tree
  standing above the level is hidden, as the ground it stands on; one standing on the level or
  under it shows whole, what rises above the cut greyed (desaturated, a little lighter, still lit;
  `above_cut.gdshaderinc`), so outdoors the trees keep their shape. The rule is in the shader (a
  height per tree), so any tree mesh follows it. Underground, the trees on the surface above stand
  above the level: hidden.
- Ghost terrain (F8 or `--ghost-terrain`; a trial, off by default): outdoors (the level at or
  above the surface at the view centre, as the level line says) the terrain above the cut shows as
  a grey ghost, 60 % of its pixels left out in a fixed pattern (`ghost.gdshader`, a second pass on
  the chunk meshes, `TerrierView.set_ghost`), over the caps, which stay; underground, none. It casts
  and receives no shadow and is not picked; a dwarf or an order it hides shows on it as its
  see-through silhouette. It costs a second terrain pass (`shots/outdoor.gd`, `--outdoor-only`).
- Matter of rock and earth (`view3d/shaders.rs` `matter`, in both ground shaders, so outdoors too): no texture, drawn
  from the place in the world: rock in broad beds of large facets, with cracks that come and go (whole, they made
  a mason's wall); earth in uneven layers with grey pebbles (brown ones on straight layers read as knotted
  planks). At 0.4 of it on the floors, where things lie; none on the grass, the ladders and the caps; it fades
  out from afar, where it would be a grain. The facets turn the normal, so the sun and the lamps play on them.
  About 0.1 ms of GPU time at most on an RTX 4070 at 1280 x 720. Shots: `--matter-only` (`shots/matter.gd`, `84*.png`,
  without it then with it, in no other run).
- Under the open sky (`view3d/shaders.rs` `SHARED`, in both ground shaders): the mountain's rock drifts in hue, its beds in
  brightness, and moss grows here and there on its flats (`mountain`), but on no raw floor under a roof (`mesher::SHELTERED_ALPHA`); faint shadows of clouds cross the country with
  the wind (`clouds.gdshaderinc`: in the cut well under a level's step, so they are not read as a hollow; still while paused or
  with `--no-wind`, where they lie); the turf over the side of a grass block hangs in blades of uneven length over
  its earth (`bare`, on the faces the mesher marks `FRINGE`), a plain edge from afar. Where turf meets bare ground at
  its height (dug earth, the mountain's rock), it grows over the edge in a wavy border of blades with a thin shade
  under it (`mesher/borders.rs` `add_overgrown_edges`), or dug earth lay in the meadow as tiles cut with a ruler.
- The cut mass round the rooms (`view3d/shaders.rs` `mass`, in the caps' shader) is sawn rock in cracked blocks, or earth with
  clods and pebbles, in broad patches a little lighter and darker, which alone are left from afar. It stays as dark as
  its colour (`cut_style::CAP_EARTH`, `CAP_ROCK`), so that what is dug stands out: `readability.gd` measures it.
- A hill's top in the cut is tufted turf (`view3d/shaders.rs` `sward`) that grows in blades over the mass beside it, up to
  about half a block (`mesher/borders.rs` `build_fringes`): square by square, its outline was a flight of steps.
  Earth runs over the edge of rock the same way, without blades.
- The meadow and its slopes have the same tufts, fainter (`view3d/shaders.rs` `lawn`), in the whole world and in the cut.
- Day and night (`daylight.gd`, main.gd `_light_hour`): a day is 9,000 ticks, 15 minutes at normal speed (`crates/sim/src/day.rs`: told from the game's
  tick, so it is saved with it; no rule of the game depends on it yet), and a new game starts at 8. `HOURS` has the sun, the ambient light, the sky,
  the mist, the dew and the fireflies hour by hour: a pink dawn with a thin mist on the meadow (`mist.gdshader`, four sheets), lilac shades and dew that
  glints from near, a fresh morning, clouds whose shadows cross the noon (`clouds.gdshaderinc`, `cloud_shade`; on the trees too, and fainter in the cut,
  `CUT_CLOUD`), pollen in the afternoon and in the evening a few leaves off the round trees (`motes.gdshader`), blue shades, a violet dusk, a blue night only
  just seen, with fireflies (`firefly.gdshader`). What moment it is stands
  at the top left (`sky_clock.gd`), the hour in its tooltip. The sun turns with the hour in the whole world; in the cut and the planning view it stays that of
  noon and what is out of doors is darkened instead (`TerrierView.set_sky`), as what is underground has no hour. At night the engine's light stays up
  in the whole world too, and the ground, the trees and the dwarves are darkened (`outdoors`, `open_light`), so that a lamp's light shows on the
  dwarves. Out of doors the dwarves light their lamps as it gets dark, one after the other (`DwarfView.dusk`), a hand to the hat when it is free
  (`Gestures.light_up`), and see by them in their own view, which has the mist from inside.
  `--hour=23` holds the hour; the shots and the benches are at noon. No cost to speak of: GPU time 1.1 to 1.4 ms at any hour over the whole world at
  2560 x 1440 (RTX 4070). Shots: `--hours-only` (`shots/hours.gd`, `126*.png`, in no other run).
- A click on a torch, in the level cut with no tool in hand (0), puts it out, one more lights it again (main.gd `torch_at`, `switch_torch`;
  `Sim::light_torch`, saved with the wall's block). The line under the level says so when the pointer is on one.
- A dwarf followed in the whole world who goes under ground takes the view with him, cut at his level, and back up when he comes out
  (main.gd `_dive`); a cut the player chose himself stays.
- Lamps on the hats (F9 or `--no-lamps`; a trial, on by default): in the level cut, what is dug with ground
  over it keeps only `cut_style::GLOOM` of the day's light (its walls turned away from the sun `GLOOM_LEE` more:
  they were black), and the hard hat's lamp of each dwarf awake
  there, on the shown level, lights the floors and walls ahead of him (`main.gd` `_shine`, `DwarfView.lamp`), where his
  head is turned; the glow on its glass is drawn before the hat, or behind it when he looks away (`_place_glow`).
  No engine light: Mobile takes 8 per mesh, and a chunk is one mesh. The cut shader adds up to
  `cut_style::LAMPS` (40) of them itself, the level's torches after them, only on covered pixels in reach, and walks the level's blocks
  (`TerrierView.update_solid`, a texel a column) from the pixel to the lamp, so a wall stops the light.
  A dwarf puts his lamp out where a torch in sight lights him (`TerrierView.torch_lit`,
  `cut_style::TORCH_LIT`), or the day (`DAY_LIT`), and anywhere in a room with torches, up to 10 steps from one (`torch_room.rs`;
  a room ends at its doors), or he would dazzle the others for nothing.
  The day comes in through what is open to the sky (`crates/gd/src/daylight.rs`): down a ladder's hole or a shaft it keeps
  0.82 of itself a level, nearly all in a wide pit, and 0.74 from a cell to the next out of the sky's sight, round corners
  too, so a room is light by its ladder and dark at its end, a tunnel by its mouth. When a block is dug or laid, worked out again only in
  the columns within `REACH` (13) of it; for the whole world when that is another one, or its highest block is higher or lower than before. The shader
  has the shown level's (`day`, a texel a column).
  A torch's light dances a little (`cut_style::dance`: its strength, and how far its flame leans) and the dwarves
  cast their shadows in it (`TerrierView.set_figures`, the shader's `past_figures`): no shadow map, each dwarf is an
  upright board facing the flame, on which the shader draws his trunk, head, hat and limbs from where his bones
  are (`DwarfView.figure`), so his shadow moves as he does, on the floors and up the walls, softer farther from him. 24 dwarves in one room lit by torches: 0.27 ms of GPU time, 0.20 without shadows (RTX 4070 at 1280 x 720).
  It is cast from `SHADOW_FROM` over the floor, higher than the flame, or it would have no end. The flame itself moves in the shader (`flicker`),
  and is left out on a full wall with its back to the camera (`turned_away`), over whose top only its tip came. All hold still
  while paused.
  Past a corner the light ends softly (`seen`: a lamp has a width). What a dwarf holds is in his shadow too.
  Dwarves, what lies there, chips and dust take the light of where they are (`TerrierView.figure_fade_at`,
  `cut_style::figure_light`: the same sum, on the CPU, one factor each; the items' every `RELIGHT_EVERY`), but never as
  dark as the ground, to stay easy to read; the caps keep the even light. Under a stone, a crate or a pile of logs
  the sun does not reach, a soft dark disc (`ground_items.gd` `_ground_items`), without which it seemed to float; a little fainter in the sun,
  whose shadow falls behind it. On an RTX 4070 at 1280 x 720, GPU
  time 0.22 ms with 3 lamps and 0.63 with 40 in one room (0.2 without any). Shots: `--lamps-only`
  (`shots/lamps.gd`, `83*.png`, in no other run).
- A crown between the camera and a dwarf, an item or an order in sight (`TerrierView.is_out_of_sight`:
  nothing under the shown floor or the ground) is thinned (`tree_crowns.gd`
  `_thin_crowns`: 60 % of its pixels left out in a fixed pattern, its shadow whole), so the player
  sees who chops under it and what lies there. Only when its leaves are on the line from the
  thing to the camera (`Props.crown_meets`; a dwarf's head, the middle of a crate): a tree
  beside it stays whole.
- The cut is at `l + 0.999` (`mesher::CUT_HEIGHT`), drawn lower with low walls (X, see
  ["Tools in 3D"](#tools-in-3d)); what follows is with full walls, as tall as the
  dwarves (just under 1: at exactly 1 the caps fought with the cut blocks' own tops). From the
  isometric camera a wall hides the floor behind it (all of a one-wide tunnel's floor); what it
  hides of a dwarf (his ground ring too), a stone or an order marker's top shows through it as a
  hatched silhouette, a dwarf in his map colour (`xray.gd`, `xray.gdshader`: a second pass drawn
  only where the object is hidden, never over a dwarf or a stone that shows, nor a tuft of grass or what else is wild: `view3d.rs` `WILD_STENCIL`). In the whole world a
  tree, a slope or a cliff in front is seen through the same way, but not the ground over a dwarf, a stone or an order
  (`slice::buried`, from `TerrierView.roofs`): a digger levels down, drawn over the grass, read as
  standing on it, and trees thinned for him; the journal and the level cut tell of him. In level mode
  what is under the level's floor stays hidden, a dwarf with all he holds by where his feet are
  (and a pickaxe swung up through a low wall's top is not drawn that long: `dwarf_view.gd` `_keep_under_cut`). The floor itself does not show through. The
  level's own ramps are not cut: their low end is on the level's floor and they lead up out of
  it, so they stand whole, up to the level above, uncapped (the chunk meshes flag a ramp's faces
  in UV.y and the cut shader keeps those of the shown level; where a cut cube beside the ramp hid
  one of its sides or its high end, `mesher::build_caps` adds that face above the cut). The
  hover's wedge and a queued ramp order's follow the same rule.
- No remesh on a level change. The chunk meshes carry each vertex's block height (UV.x); in level
  mode they draw with one shader material (`view3d/shaders.rs` `CUT_SHADER`) that collapses blocks above
  the level and discards fragments above the cut; the chunks wholly above it are hidden (`show_chunks`), but
  with the ghost terrain, which draws them. The caps are one mesh per tile of
  the map (`mesher::build_caps`), one extra draw call each (plus its shadow). Those of the last 4 levels left are
  kept and put back when one is shown again, but for the tiles where something changed since (`turn_cut`): 1 to
  1.6 MB a level at 128 by 128. `--caps-only` (`shots/caps.gd`, no shot, in no other run) checks that they are those made all anew. In the whole world the chunks draw with `WHOLE_SHADER`.

The whole world's look (`crates/gd/src/meadow_style.rs`): at its blocks' own light green, the flat
ground, the slopes and the trees ran together. The grass is deeper (`MEADOW`) and drifts between
two greens (`TINTS`); its slopes are darker than any flat ground, whichever way they face (`SLOPE`);
it gets lighter level by level (`RISE`, from the land's median height, so a plateau on one side does
not darken the plain); faint tile lines on the flat tops (`GRID`). The crowns are darker than their
models (`Props.CROWN_SHADE`), in the level cut too. The trunks spread at the foot and have plates of bark,
drawn by the shader (`tree.gdshaderinc`, `bark`), less orange than their models' (`Props.BARK_HUE`), or they
read as dug earth. The sun is strong and the ambient light low
(`sun.tscn`, `environment.tres`), but for the level cut, whose pale floors it washed out
(`main.gd` `CUT_SUN`). A step of the country, over grass or in a column nobody dug, is green all over (`mesher::is_bank`): of
bare earth, the corner between two slopes read as a hole and the mountain was spotted with brown. Where a step is two blocks high, the earth under
its turf is green too. Only under the open sky: the walls of a room dug under a hill are earth. Brown sides mean someone dug.
Rock and earth turned away from the sun are lifted and warmed (`LEE`): under the blue sky alone, half the turns of the
camera showed cliffs in navy blue.

A grass ramp and the angles between two are drawn as one rounded bank (`World::bank`, `world::bank_height`,
`mesher::add_bank`), darkest where it is steepest (`BANK_STEEP`): wedge by wedge, corners were a clutter of triangles. Between a
straight slope and a round one (`BANK_ROUND`). Only where a ramp leads up: a step without one is a wall, for a slope that nobody
can climb would lie. Looks and feet only, the rules know wedges. Shots 109: `--meadow-only --world=128 --calm-land` (`shots/meadow.gd`).

The sun's shadows: an orthogonal camera's far plane bounds Godot's shadow map, whatever the sun's own distance, so `_fit_shadows`
sets both planes to what is on screen (`TerrierSim.view_depths`), about 36 m deep instead of 360 in a usual view: some ten times finer
for the same 4096 px. The sun stands high and aside of the camera (`main.tscn`): lower, a crown's shadow lay apart from its tree and seemed to float.

The leafy trees and the bushes are tufts with ragged rims over a dark heart (`tools/blender/make_trees.py`, `wild.rs` `tuft`), light
above and dark below; as balls of facets they read as green balloons. A crown is narrowed where another tree is
near (`tree_crowns.gd` `_tree_room`, `Props.CROWN_NARROW`): two cells apart, they went through each other.

The cut's look (`crates/gd/src/cut_style.rs`; not the whole world's, L off, nor the 2D map's):

- neighbouring greens, the hills the deeper: the grass of the floors is a little paler and greyer
  (`cut_style::MEADOW`), the level's own slopes softer than their own green (`HILL`; at its full hue
  they caught the eye before the dwarves and the orders), a hill's top (a grass block with
  nothing over it, `mesher::is_turf`) a little deeper than the floors (`CAP_TURF`), its tile lines as faint as the floors', bordered by a
  dark green line (`TURF_EDGE`), with the contour only along what is dug in it. All one green, before, floors,
  slopes, tops and trees ran together; dark tops on pale floors, after, were too hard on the eye. Brown means ground goes on above: with every cap brown, a
  low hill read as a field of soil or a pit. But only a hill has a green top (`hills.rs`): a patch no wider than the meadow it stands on. One level under
  the meadow, the whole country is such a patch: it is cut in brown, or a stairwell seemed to go down through a lawn. Under the land's middle height a turf cap is darker (`HOLLOW`): a hollow
  of the country, seen from a room, was the brightest thing on screen. Trees are a little greyer too (`tree.gdshaderinc`)
  and the sun's shadows lighter (`main.gd` `CUT_SHADOW`; over the whole world a little, `WHOLE_SHADOW`).
- the grass drifts between two close greens, a warmer and a cooler, in broad patches (`cut_style::TINTS`,
  `TINT_PATCHES`; the floors, the slopes and the hills' tops alike), in hue and hardly in brightness: brightness
  tells the hollows.
- tile lines: hardly any on the meadow (7 % darker, `cut_style::MEADOW_GRID`), 16 % on the other floors and the hills'
  tops, and 30 % more on every ground round the pointer, fading out over 5 blocks (`POINTER_GRID`, `POINTER_REACH`,
  `TerrierView.set_pointer`; not over the HUD), so the cells count where one aims and the country stays calm. With a tool
  that digs or fills in hand (`main.gd` `DIGS`), every ground has at least 24 % and the walls have pale lines at the blocks' edges
  (`BLOCK_GRID`, `WALL_GRID`, `TerrierView.set_block_lines`): the blocks to choose from are seen. Not on the grass of a slope.
- tufts of grass (`crates/gd/src/grass.rs`): a few low blades on about one meadow cell in seven, in
  patches, a little greener and darker than the ground, and now and then a pale flower. They give the
  scale and show the ground nobody touched. On the floors only (not on the hills cut by the level), fixed by the place,
  part of no rule. A tuft goes with its block; it does not show in a cell with an order, a stockpile or
  an item on the ground's top (`TerrierView::update_mown`), nor from so far that a cell is under 14 px. One
  mesh a chunk, built with it, casting no shadow; in the whole world too.
- what else is wild on the meadow (`crates/gd/src/wild.rs`), by the tufts' rules and in their mesh: bushes and
  clumps of flowers in patches (one kind of flower to a patch), and rarer flat mossy stones and old grey stumps.
  Where each grows is the sim's to say (`terrier_sim::wild`), for the [berries](rules.md): a bush that bears is full of red ones, or in flower once picked; it is meshed again then, with
  the tufts of its chunk alone. The bushes are modelled (three of them, `bushes.txt`, by
  `tools/blender/make_bushes.py`: about 320 triangles of folded leaves, with how much of the sky each corner sees as its light), turned their own way and laid in that mesh: no draw of their own. The rest is looks only: nothing in the game counts them, dwarves walk through all, and a cell with an order, a stockpile or
  an item is bare. At most 0.42 block high, greener and lower than boulders and dug stones; no bush or stump beside
  a ramp or a ladder. Seen until a cell is under 9 px. Under 0.1 ms of GPU time on an RTX 4070
  (shots 85, `--wild-only`).
- wind (`godot/wind.gdshaderinc`, `main.gd` `set_wind`; `--no-wind` for none): a light breeze whose gusts cross
  the country, in the trees (a third of what they first did and slower than the grass: trunk and crown lean together, the leaves stir, their shadows follow), the grass, the
  flowers and, less, the bushes; stones and stumps keep still (`wild::STILL`). It blows on game time: paused, all
  holds still. Drawn only: a tree picked, felled or cut by the level is where it stands. No cost to be measured
  (under 0.05 ms of GPU time on an RTX 4070).
- dark caps and a contour: every other cap in a dark tint of its material, brown for earth (under grass
  too, so no cap reads as grass), grey for rock (`cut_style::cap_color`), under faint tile lines
  (30 % darker, `cut_style::CAP_GRID`), so the mass reads as solid ground whose cells can be counted
  before digging; one near-black for every material, before, read as a pit. The two are as bright as
  that one was: the floors stand out as much (`shots/readability.gd`). And a
  contour (0.1 block wide, about 2 px) on each cap along every side that borders open space at
  the level, plus a square in a room's inner corner: white and straight on a smoothed block (`RIM`), dull, brown
  or grey, and broken along its inner side on a raw one (`raw_rim`, `CHIPS`; the same white on both, before, hid which
  was which); a corner's is that of the walls that meet there. A cube beside a ramp rising along it gets
  it only along the ramp's lower `CUT_HEIGHT` (where its slope is under the cut); none towards a
  ramp's high end, nor along a hill's slope (a grass ramp not cut in between two blocks,
  beside earth: `Layer::is_hillside`; rock over a slope keeps it), where it broke into dashes. The
  contour is part of the cap meshes, lifted 0.003 over the caps (`mesher::RIM_LIFT`), so caps stay
  one draw call per tile. Their material (`view3d/shaders.rs` `CAP_SHADER`) is the chunks' plain one with the tile
  lines and receiving no shadow: nothing above the
  cut is left to cast one, and the caps' own shadow banded them across the screen at a shadow
  split.
- the floor grid, the depth steps and the depth badges below.

Under its turf a grass block is earth, in the whole world too: its sides are brown (dirt's colour)
with a green edge along the top (`mesher::TURF`, 0.15 block; none where a block lies on it), so a
corridor dug in a hill reads as dug. A ramp's sides, and what shows of a block's side beside a ramp,
stay green: brown there spotted every slope. On grass they are as bright as the turf, evenly
(`mesher::FLANK`): darkened, the sides of slopes going down away from the camera read as holes.

The floor grid and depth steps are in the chunks' cut shader (`view3d/shaders.rs` `CUT_SHADER`, level
mode only): faint tile lines (above; about 2 px, from the world position) on the tops of
the blocks at and under the level's floor, and under that floor a fade by steps, so one, two and
three or more levels down read apart: 78, 60 and 45 % of the perceived brightness, the deepest
step also cooled (less red and green), walls going from step to step (`cut_style::depth_factor`
and its constants, which the shader gets as uniforms). It only ever darkens: every factor is at
most 1, and the specular reflection fades with it (left alone, the sky's reflection lifted the
darkened floors into a pale haze, which is why the first version's fade, which also greyed the
colours, read lighter than the floor). Ground under the open sky where nobody dug takes one clear step, 89 %
and a little cooler, so a hollow of the meadow shows, then hardly fades: 86 and 84 %
(`cut_style::OPEN_STEPS`, `OPEN_COOL`). Before, from a few levels up, the whole country
was as dark as the bottom of a shaft. A column is dug once its ground is lower than when the game
began (`TerrierSim` `grounds`, the green of `TerrierView.roofs`); its hole, and what lies under any ground, keep the full steps.
Boulders, dwarves, what they carry and items fade as the ground they are on (`TerrierView.fade_at`),
dwarves and items never under 53 % (`figure_fade_at`; at the deepest step they were black shapes):
an overlay material multiplying what is drawn (`main.gd` `_fade_overlay`, `dwarf_view.gd` `_darken`;
`set_fade`: the Mobile renderer halves it, so it is given twice), the
items by their instances' colours (`_refresh_items`). A dwarf's ring does not, so he is found at
once. Trees fade in their shader by height, as open ground does, each
part as deep as it is (`tree.gdshader`, the factors from `TerrierView.open_fade_color`). Each hollow (open cells side by side whose bottom is under
the level's floor) at least three levels deep, counted from the level, gets one depth badge,
`↓3`, over its deepest cell nearest the middle of its deepest cells (`mesher::deep_openings`):
white on a dark backing, drawn over everything. The world's outer sides take no fade: they sink into the
sky's colour towards their foot, in the whole world too (`view3d/shaders.rs` `misty`). One and two levels down read by the fade's steps
and get none; past three the fade stops changing, and the bottom of a narrow shaft cannot be seen.

Levels are named from the meadow, 0: `+4` in the hills, `−3` three levels under the grass, the same number everywhere (`sim::level`; the meadow is
the commonest ground in the lower half of the heights, before anything was dug). Inside, and in what this file says of the check scenes,
they count from the bottom of the world.

In A and B the level line also says where the level is against the surface at the view centre,
`Level −3 · 7 below the surface` (nothing more under the meadow, where the level says it; `surface level` at it,
`2 above the surface` over it). The view centre is the camera's look-at point, so the dwarf's
column in follow mode: the number answers "how deep is what I look at", and it changes as the
view pans from the meadow to the mountain. The surface there is the
highest of the surface levels (the level just above a column's highest block,
`World::surface_level`) of the column and the eight around it, so a dug hole, shaft or ladder does
not read as the surface; under a hill or the mountain it is its top. Under the
mini-map, the side view (`side_view.gd`, `side.rs`) shows the whole colony from the side: all that is dug or ordered dug, however
far before or behind, over the ground of the row the 3D view looks at, higher ground behind in grey green; the dwarves, the levels'
numbers and the one shown lit. It looks to the quarter
nearest the 3D view's and keeps it at a corner (`TURN_AT`), its letters at the top corners; an eye shows where the 3D view is seen from. A click goes to a level, and to the room there if there is one;
the wheel goes a level up or down. While a room is laid out its section takes that place. Shots: `--side-view-only` (`121*.png`), in no other run. The help and level line sit on opaque dark panels. The 2D map's
line is unchanged.

The tools, in the tool bar's order (their keys: see ["Tool bar"](interface.md#tool-bar);
`Tool::ALL` in `crates/gd/src/tool.rs`):

- 1 Dig: a wall of the shown level becomes air. Never the ground underfoot: a stray click there would
  drop a level.
- 2 Dig down: a floor block with open air above it, seen under the shown level, becomes air. Never a wall.
  Each refuses the other's blocks, on the map as in 3D, before the click (the hover grey, the level line "Can't
  dig: this is the floor, Dig down (2) takes it"), and a drag stays on its tool's level wherever it was
  begun: Dig's on the shown one, Dig down's on the floor under it (`Tool::wrong_level`, `drag_level`; a rule of the
  pointer only: the sim takes either order on either block). A mound rising on the shown level is a wall.
- 3 Stairs: a click places them on the floor pointed at, going down, or in a wall of the level, going up; PgDn / PgUp (G / T) then say how far
  they go, a level at a time, down below their start and up above it, while the shown level stays; R puts them in the next place there is
  round their start; a click on another cell moves them there, Enter or their button orders them (no click does), Esc or a right click drops them. A click beside stairs ordered already, and opened, leaves them as they are and lays out others there. The game is paused meanwhile, as for a room.
  All of them is drawn through the ground, the cell they lead to in yellow, with a tag at their end (`stairs_tag.gd`): "Down 4 levels: 7 → 3", "10 blocks to
  dig". Too far, they are red, with the blocks that stop them and why, "6 at most here: the bottom of the world"; Enter then takes them as far as they can go.
  The section beside shows them too (`section_view.gd`): their end is pulled there with the mouse, or the wheel turned.
  One level is a ramp: down, a floor block becomes a ramp of its material, its high end on the dwarf's side; up, a wall at his feet becomes a ramp rising away
  from him, and the block above it is cleared in the same job (headroom). At the foot of a step to another floor, a level up, they
  are laid on the cell pointed at, with a stone, and so are they at the head of a flight that comes up to that step (`tool::links`, `OrderKind::Build`; the tag says when there is none left), and R carves them in the step instead; from its top, they are
  carved in it, going down. Two levels or more, 39 at most, are a spiral of 2 by 2 cells, the stairwell of the room tool, dug and
  changed as one: its tag, or a click on it with this tool, opens it again.
  Under ground, "Up to the surface" on their card, or Home, leads them out: from their cell, or the nearest of its level they can go up from (by a wall: over the middle of
  a room there is only air), as many levels as it takes (`TerrierSim.stairs_to_surface`); moved by a click, they still go there.
  Rules: `crates/gd/src/stairs.rs` (`TerrierSim.check_stairs`, `order_stairs`), places: `tool::flights`, `tool::wells`. Shots: `--stairs-only` (`shots/stairs.gd`, `113*.png`, in no other run).
- 5 Ladder: a click places a ladder on the cell (the HUD: "Ladder · level 7: PgDn / PgUp to set
  the depth"), PgDn / PgUp take it down or up to the shown level ("Ladder · level 7 → 3 · 4
  levels"), the next click orders it; Esc or a right click drops it ("Ladder dropped"), as does
  a change of tool or view. It is no drag: a level change sets its depth. The hover is yellow
  where one can be placed (below).
- 6 Fell: a click on the ground a tree stands on (on the map, the tree's cell) orders the tree
  felled; a drag orders every tree in the rectangle (below). A dwarf walks next to it and chops it
  down like a dig, `FELL_HITS` hits (see ["Rules in this version"](rules.md#rules-in-this-version), felling); the tree goes, its cell
  is ordinary ground, and its logs lie there. Refused where there is no tree ("no tree to fell
  there"); a tree no dwarf can reach yet is ordered and waits, as a dig does (see the drags
  below). The cancel tool takes it off, as a dig.
- U Fill (`Sim::order_fill`, `crates/sim/src/sim/fill.rs`): a stone laid by a dwarf, one each. On a hole in the shown level's floor, however deep, it gives that
  floor back; on a floor, it puts a block on it. A drag begun over a hole takes the holes of its rectangle only, one begun on a floor the
  cells whose floor is whole. In 3D a hole is pointed at by its opening (`slice::pointed_hole`). The line counts the stones, and says when there are too few: the
  orders wait for rock to be dug. A drag's are cancelled as one, and laid from a hole's edge inward, from a floor's far end
  back. Refused: a block there already, no rock beside it or under it, a ladder's way, or a dwarf cut off (then none of the drag is
  ordered). It is rock again, and can be dug. Shots: `--fill-only` (`shots/fill.gd`, `103*.png`), in no other run.
- 7 Stockpile: press on a floor, drag, release: the rectangle between the cells on the two blocks
  picked, on the first one's level, becomes stockpile where it is known flat floor (the rest is
  skipped); while dragging, a rectangle shows it (on the map in the stockpile's mauve with a light
  edge, in 3D yellow). A drag that starts on a stockpile cell takes the rectangle's stockpile
  cells out instead (while dragging, on the map a dark veil with a grey edge, in 3D grey-blue):
  the cancel tool takes off orders only, and this needs no other key. The HUD says how many
  cells were laid out or taken out, or, when none could be, "Stockpile dropped:" and why
  (`StockpileError`, the first corner's reason). The hover is yellow where a drag may start.
- 8 Smooth: a drag over a room, begun on its floor or a wall, orders each wall of the shown level in it,
  and each of its floors under a roof, that is not smooth yet; a click, the wall or floor clicked. The HUD counts
  both: "Smooth: 6 × 6, 16 walls and 16 floors to smooth", "Smooth ordered on 16 walls and 16 floors". Refused on
  what is no wall of a room ("smoothing takes a wall, with open ground beside it"), no floor under a roof, or is
  smooth already. The wall of a room several levels high is taken up to its ceiling, pointed at anywhere on its height; it is marked on the side
  that shows (`TerrierView.wall_shown`). A dwarf works it with his pickaxe, `SMOOTH_HITS` hits, and
  hangs a torch now and then (see ["Rules in this version"](rules.md#rules-in-this-version), smoothing).
- 9 Cancel: a click takes off the orders the map shows in the cell, on the shown level (its
  orange, or a ladder's sign still to dig there); a drag those in the rectangle, the preview a dark
  veil around them, as the stockpile's taking out, the HUD counting them ("Cancel: 4 × 4, 16
  orders to cancel"), then "Cancelled 16 orders", or "Can't cancel: no order here". Waiting or
  not, taken or not: a dwarf walking to a cancelled block, or digging it, drops it at once (the
  hits done are lost, the block stays as it is), and goes on to other work. One step of a ladder
  cancels the whole ladder still to dig: its levels not carved yet, and the dig over its top, so no
  half ladder is left that leads nowhere; the levels already carved stay (`Sim::cancel`,
  `crates/sim/tests/waiting.rs`). No undo.

In 3D a drag's second corner (stockpile or dig tool) is, over a block above the first one's level
(a cliff face, a rise), that block's column, as it is over a block of that level when the drag was
pressed on a side face (a drag along a wall's faces); otherwise it is the cell under the cursor on
the horizontal plane through the press point (for a press on a top, that top as drawn), not the
block the cursor ray meets: past that plane (ground dipping a level, a slope, a cliff's rock under
the ground at its foot) that block lies a row or more aside, and a drag along a row gave a
rectangle two rows wide (`_drag_end` in `main.gd`). A wall that steps back (a concave corner)
still gives a wider rectangle when the drag follows it: a rectangle cannot follow it.

What an area order leaves out because something stands on it (a tree, a boulder, a ramp or a ladder,
`crates/gd/src/blocked.rs`) is marked, as the level cut often hides the thing itself: while dragging, a red tile
with its icon on the block (`main.gd` `_show_blocked`; a red cell with its sign on the map), and the readout
says "8 blocks to dig, 1 under a tree"; the order's message says why, "Dig ordered on 8 of 9 blocks: a tree
stands on 1", and the marks stay 4 s (`BLOCKED_TIME`), or until the level changes or another drag starts. A
click refused for the same reason marks its block too. Blocks already dug or ordered are not marked. Nobody
fells the tree by himself: that is the player's order. Shots: `--blocked-only` (`shots/blocked.gd`,
`80*.png`, in no other run).

Dig, Dig down, Fell and Smooth also take a drag: press on a block, drag, release on another: the tool's order
goes on every block of the rectangle between the two, on the first one's level, that the sim
accepts as an area (`Sim::order_area`, through `TerrierSim::order_area`); the others are skipped,
with no message each (but see below: something in the way). A block a click would take is taken; so is one no dwarf can reach now that
a dwarf can reach once the rectangle's other blocks and the orders already queued are dug, so a
room drawn into a rock face is ordered whole in one drag and dug from its face inward. A block
that stays out of reach even then is ordered too and waits for a way in, as a click on a block
out of reach is (`DigError::refuses`: "no dwarf can reach it" refuses nothing): so a room drawn in
the rock before its entrance (or beyond a chasm) is ordered whole, nothing of it is dug, and once
the player orders its entrance, or anything else opens a way to it (a ramp, a ladder), it is dug
by the usual rules (`crates/sim/tests/waiting.rs`). The sim takes them in waves: first what a click takes now, then, on the world
as the colony knows it with every queued order done, each block left out whose cells around it a
dwarf's region reaches there and that passes the trap rule there, again with those done, until a
wave takes none, then last the blocks still out of reach (about 2.5 ms for a 20 by 20 room into a
face, 0.8 ms for one with no way in: the two `_area_tick_timing_50_dwarves` of ["Performance"](performance.md), release build, 31 Dec 2026). The trap rule holds for an order out of
reach as for any (checked when given, when taken and at its last hit); a click on a block out of
reach is refused at once, as the drag leaves it out, when it would trap a dwarf once a dwarf can
reach it, with every queued order done (`Sim::check_order`: "a dwarf would be cut off from
ground he can reach now"). Ordered before its way in is, it is checked when a dwarf takes it. It reads the unknown as the rock it looks like, as a click does, so the count tells
nothing about what is hidden; a cavern the digging opens shows as any cavern does, and an order
on a block it turns out to be open space fails ("nothing to dig there"). A block waiting this way
is a queued task like any other (its marker shows; on the map an unknown one is a blank orange
cell), kept however long it waits and saved with the game: no dwarf takes it until a block next to
it is dug, and it costs idle dwarves no plan and no path search per tick (`assign` skips tasks
next to no region a dwarf walks in, a dozen cell lookups each in the cached regions); they go on to
other work, hauls and free time ("no task he can reach"). The hover line over it says so: "Dig:
rock wall on this level, ordered, waiting: no way in yet"; over a block not ordered yet whose
order would wait, "…, no way in yet: the order would wait" (the hover stays yellow: it is given). With Dig a drag
orders the walls on the level, with Dig down the floor blocks under it. While dragging,
once the cursor has left the first block, a rectangle shows the blocks the order would take, in
the orders' orange (on the map their fill with a light edge; in 3D a translucent box over the
blocks, a deeper orange than the queued markers, with a strong edge, cut like the hover box:
`drag_box.gdshader`): the box around them, asked of the sim without ordering (`TerrierSim.check_area`,
again when the rectangle, a block, the items or the orders change), so air or refused blocks at its edges are left out; when
there are none, the whole rectangle veiled on the map, grey-blue in 3D. The HUD says the
rectangle's size and that count while dragging: "Dig: 1 × 4, 4 blocks to dig", or "Dig: 5 × 1,
nothing to dig here". Like the count on release, it reads the unknown as the rock it looks like.
The HUD says how many blocks were ordered, "of" how many when some were skipped, or, when none
could be, "Can't dig:" and the first block's reason. A release on the block pressed is a click:
the order there, as before. A drag over queued blocks skips them, as a click on one refuses it
("already ordered"); the cancel tool takes them off. A drag under way is dropped, with no order, when the view,
the level, the level cut or the tool changes, on Esc, or when it is
released over the HUD, the mini-map too; the HUD says so ("Drag cancelled", "Nothing ordered:
released over a panel"). The stairs take no drag: a click places them. Fell's drag takes the trees the map shows in the rectangle's columns at the shown
level (on it or below it, as their `♣` or trunk `○` is drawn), whatever their height; one no dwarf can reach is
ordered and waits, and the HUD counts trees: "Fell: 4 × 3, 5 trees to fell", "Fell: 2 × 2, nothing to fell
here", "Fell ordered on 5 trees". Dwarves spread over such an area by the usual assignment, each on his own block
(`several_dwarves_dig_an_ordered_area_at_once` in `crates/sim/tests/scenarios.rs`: a 4 by 3
rock outcrop, 460 ticks for one dwarf, 180 for three digging at once, 189 for four;
`a_room_dragged_into_a_rock_face_is_ordered_and_dug_whole`: a 3 by 3 room into a cliff, 359 ticks
for one, 165 for three or four, and a 5 wide, 4 deep one, 788 for one, 330 for three, 242 for
four).

Ladder (the ladder tool): a ladder block (`Shape::Ladder`, `Block::ladder`), one cell stacked over
several levels: a dwarf moves in place, one level a move, to the ladder block above or below
(`MoveKind::LadderUp`, `LadderDown`, `LADDER_STEP_TICKS` 12 both ways at either pace; the
cheapest route by `MoveKind::cost` picks it over a longer way round by ramps). A ladder block
rests on a cube or another ladder block (`World::set` panics on taking its support away); the
air over the top one is where it leads. A level of it is the top (`↓` on the map, it leads
down), the middle (`↕`) or the foot (`↑`), on a grey-blue fill. The hover line names it and,
as a ladder takes no order, says the tool's refusal as a click would ("Can't dig: a ladder passes
there (ladder in rock on this level, block …)", "…, its top" over its top block). A dwarf on a
ladder's cell hides its sign, as he does a ramp's or an item's, and the cell keeps the ladder's
grey-blue fill. In 3D a ladder cell is an open shaft, uncapped by the level cut and outlined by
the cut's contour like any open cell, with a wooden ladder up it (`mesher::add_ladder`): two
light oak rails (`LADDER_RAIL_WOOD`, 0.45 m apart, wider than the dwarf's shoulders so they show
on both sides of a climber) and eight paler rungs a level (`RUNG_WOOD`, a step of 1/8 m, under
the dwarf's knee), both lighter than dirt and warmer than rock, against one wall of the shaft
from its foot to its top, where its rails stick out 0.45 over the way out, so the mouth shows
from the surface. The level cut draws the ladder going up out of the shown level whole over the
cut, as the level's ramps (`mesher::build_ladder_exits`, with the caps), so a dwarf climbing out
of the level is drawn on a ladder, and a white rim outlines the way out's floor edges where the
ground around is open. Beside each ladder it shows, the cut puts the map's sign (`↓ ↕ ↑`, light on
grey-blue; `mesher::ladder_marks`), a badge 1.3 blocks from the shaft on the side of the ladder's wall, so off the ladder and a dwarf on
it, facing the camera and drawn over everything (it and the depth badges keep their size on screen from near,
`TerrierView.size_badges`: full size, it hid the dwarf beside it): from above a ladder is a dark hole, and from the
other angles a slope or a wall may hide most of it (`tools_3d.gd`, `76*.png`). The whole world has
none. The wall is the ladder's own, fixed when it is ordered and saved with its
blocks and orders (`Shape::Ladder(Dir)`, `OrderKind::Ladder(Dir)`): the side with a cube beside
the ladder's cells on the most of its levels, ties going east, north, south, west (east and north
are the far sides from the starting camera, so it shows down the shaft;
`sim::ladder_wall_for`), or the wall of the ladder or ladder order it continues. Whatever is dug
later, a room beside it or the rock behind it, it stays on that wall. A dwarf on it faces it and
is drawn against it (see ["Dwarf model"](dwarves.md#dwarf-model)). From a camera turned so its wall is near, the shaft's
near rim hides the ladder of the level shown; the level's ladder over the cut still shows, from
behind (its rails' backs are drawn). Placed on a cell of
level `a` and the map shown at `b`, the ladder links the two (`tool::ladder_levels`,
`sim::ladder_steps`): down, the cell's block dug when solid, then each block under it carved
into a ladder block (`OrderKind::Ladder`, a dig task: a rock block gives its stone), down to
`b`; up, the cell and the blocks over it carved, then the block over the top dug when solid
(the way out); an open floor is not carved upward ("nothing to dig there"). Every level but the
first is worked from the one before it, so no dwarf can reach it now: as for an area, such a level
passes the trap rule once every queued order, the ladder's earlier levels included, is dug, if a
dwarf can reach it then, and is ordered to wait if not (a ladder from a cell nobody reaches yet
waits whole) (`Sim::order_ladder`, `order_area`'s rule); the ladder stops at its first level refused,
for any reason a click gives, the levels before it ordered, none after
(`crates/sim/tests/ladder.rs`); when not one level passes, nothing is ordered, not the dig at its
end either. A level needs something solid under it (a cube or a ladder level): the ladder tool
says where that fails by the level's number, as the HUD names levels (`sim::ladder_stop_reason`).
The HUD counts levels ("Ladder · level 7 → 3 · 4 levels", or "Ladder · level 7 → 5 · 2 of 4
levels; stops at level 5: open air under level 4"), and the click says "Ordered: " and the same;
when no level would be carved, the preview and the click both refuse it, "Can't carve a ladder:
open air under level 6", as a click placing it on a cell where no level down or up can be carved
does. On each level's map the cell shows the sign the
ladder will have there, on the orders' orange, with how far its nearest level is; in 3D a box
over each block it would order, and a grey-blue one over the block where it stops.
Ordered over the unknown (read as rock), a ladder may find open air under a level when that
level's first swing reveals it: that level fails (`a cavern opens under level 4`), and with it
every order of the ladder not done yet, as a cancel takes them (`Sim::cancelled_with`), so no
level is left waiting under a cavern nobody can enter. The levels already dug stay, a shorter
ladder. One event (`Event::LadderStopped`, instead of `OrderFailed`), one journal line:
"Ladder 6 → 1 stopped at level 4: a cavern opens under level 3", or "Ladder 5 → 1 dropped: a
cavern opens under level 4" when not one level was dug (`crates/sim/tests/ladder_cavern.rs`). An
order merely out of reach is no failure: it waits. Once ordered, until dug, its cell shows on each level the sign
it will have there, dark on the orders' orange (`slice::queued_ladder_sign`), and in 3D each
level's order box holds a pale ghost of the ladder to come against its wall
(`TerrierView::ladder_ghost`), up to the level shown. A ladder cell
takes no item, stockpile or other order ("a ladder passes there"; the block a ladder rests on:
"a ladder rests on this block"), and free time keeps off it. The sim keeps no list of ladders: a
ladder is the column of ladder blocks and ladder orders it is part of, read from the world
(`Sim::ladder_at`), so two ladders one over the other with a level between them are two, and one
once joined. The hover over a ladder outlines it, with how far its nearest level is, and names
its levels and how many it climbs, as placing it said ("Ladder · levels 3 ↔ 7 · 4 levels",
`TerrierSim::ladder_hover`). Shots: `shots/ladder.gd`, `--ladder-only` (58 to 62).
Saves before format 11 had no wall: on load each ladder (its blocks and orders, column by column)
gets the wall the rule above gives it in the loaded world, the same on every load.

Direction rule: a ramp's entrance is the side a dwarf walks onto it from, its high end for a ramp
down (he comes from one level up), its low end for a ramp up. On a block, the stairs tool proposes,
among the directions the sim accepts there (so the entrance is on a side some dwarf can reach),
the one that goes on from the ramps beside it, carved, natural or ordered: the next step of a
staircase (in line, a level up or down, rising the same way), then a wider ramp (side by side,
rising the same way; `tool::ramp_fit`); with none, the one whose entrance is nearest a dwarf, ties
going east, south, west, north (`tool::default_rise`). A block at the foot of a ramp and of its
level can take no ramp that joins it: there, pointed at on its own level, the stairs go on down, with the next step
one level down (`TerrierSim::stairs_proposed`). A ramp that joins
none of those beside it is told before the click, at the bottom ("This ramp does not join the one
beside it (R turns it)"; at the foot of a ramp only ordered yet, to wait until it is dug). Where the cursor is within the cell plays no part, and the proposal stays
while the cursor stays on the block, even as dwarves walk (`TerrierSim::tool_order`). R turns it
to the next accepted direction, clockwise, and says the way they go up
now ("No other way" when there is none). The click places exactly what is shown.

The block each dwarf is digging has a light box over all that hides it, beating (`work_marks.gd`); from when he takes it until he strikes it, the same one blinks, gone between two beats. When it is over the shown level, a frame on the floor
under it stands for it; one deep under the land, seen from outdoors, has none, only the way down to it is marked.

In the 3D view the stairs tool's hover shows the future ramp as it will be: the terrain around the block is meshed from a
copy of the world with the order done (`TerrierView.set_ramp_preview`: the block turned into the
ramp, the block above cleared when solid; only the chunks around it and the level caps, again
whenever the hover or the world changes), and a translucent yellow wedge lies over that ramp
(its geometry and level cut rule in Rust, `TerrierView.ramp_wedge` from `mesher::ramp_wedge`,
which `order_markers.gd` `_wedge_for` only draws). So the ramp sits at its level with a ramp's proportions, in the
space it will clear, cut by the level like any ramp, and whatever stands in front hides it. A
queued dig or smoothing is a box with a light orange fill and strong edges (`ORDER_FILL`,
`ORDER_EDGE`: more fill hid the hall it covers); the ladder tool's preview is drawn the same way.
A queued ramp order leaves the terrain as it is until the dwarves carve it: its marker is an orange
box on the block above when the order clears it, as for a dig, and an orange wedge where the ramp
will be, depth-tested where the view ray enters the blocks the order clears, so the block it is
carved from does not hide it but terrain in front does (`order_wedge.gdshader`). A carved ramp looks like any
other ramp of its material: carving cuts through the turf, so a ramp carved from a grass block is
dirt, like a trench floor (`BlockKind::cut_into`); only the world's own ramps are grass. Where the order is refused the block shows in a thick frame of a deep, nearly opaque red
(`main.gd` `REFUSED_COLOR`, also the refused click's flash; a lighter, half transparent red read as
orange, like the dig markers), and the reason comes with the click (the message, on the HUD's dark
panel like the help lines, sits at the bottom centre, sized to its text, and wraps only when wider
than the screen). The map keeps its wedge, rising the way the ramp would.

Trap rule: an order is refused ("a dwarf would be cut off from ground he can reach now") when, for
any dwarf, the world after it no longer lets him walk between all the cells he can walk between
now that are still ground to stand on, or leaves him none. That covers digging away the way back
(a two-deep hole between him and the stairs, a ramp he came down), and also cutting off empty
ground from him, which is refused too (a deliberate simplification: it is one rule, and it never
leaves a dwarf stranded). Dwarves who can walk to each other share one check (`Sim::reaches` gives
one region per such group). It is checked when the order is given, and again when a dwarf takes
the task, then with every task other dwarves are working on done too: they dig at the same time,
and two orders each harmless alone can trap together (the task then fails with the same reason).
It is checked once more just before each block of an order changes, as the world and the dwarves
are then: an order done meanwhile can open ground (a ramp) that this one cuts off again, with a
dwarf on it. There ground nobody stands on may be cut off (a ramp up's headroom opens the top of
the wall it is carved into, and its carving closes it again), but no dwarf from the others or
from the sky (`Sim::change_traps` in `trap.rs`); otherwise the task fails with the same reason.
