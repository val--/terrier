// What the boxes drawn by their edges measure, in world units, whatever the node's scale (drag_box, order_box, site_mark, work_box).
vec3 scale_of(mat4 model) {
	return vec3(length(model[0].xyz), length(model[1].xyz), length(model[2].xyz));
}

// How far a point of a face is from the nearest edge, `in_by` being how far it is from the box's faces along each axis: zero along the
// face's own, and the middle one of the three is the one.
float edge_by(vec3 in_by) {
	return in_by.x + in_by.y + in_by.z - min(in_by.x, min(in_by.y, in_by.z)) - max(in_by.x, max(in_by.y, in_by.z));
}
