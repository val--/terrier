// A share from 0 to 1 that is always the same for a square. In whole numbers: with fractions, the two sides of a square's edge could be rounded
// apart, and a cloud ended on a straight line.
float hash(ivec2 p) {
	uint n = uint(p.x) * 1597334677u ^ uint(p.y) * 3812015801u;
	n = (n ^ (n >> 15u)) * 2246822519u;
	n = (n ^ (n >> 13u)) * 3266489917u;
	return float((n ^ (n >> 16u)) & 0xffffu) / 65535.0;
}
