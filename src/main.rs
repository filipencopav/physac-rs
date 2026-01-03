#![allow(non_snake_case)]
#![allow(dead_code)]

use std::time::Instant;

const PHYSAC_MAX_BODIES: usize = 64; // Maximum number of physic bodies supported
const PHYSAC_MAX_MANIFOLDS: usize = 4096; // Maximum number of physic bodies interactions (64x64)
const PHYSAC_MAX_VERTICES: usize = 24; // Maximum number of vertex for polygons shapes
const PHYSAC_DEFAULT_CIRCLE_VERTICES: usize = 24; // Default number of vertices for circle shapes

const PHYSAC_COLLISION_ITERATIONS: usize = 100;
const PHYSAC_PENETRATION_ALLOWANCE: f32 = 0.05f32;
const PHYSAC_PENETRATION_CORRECTION: f32 = 0.4f32;

const PHYSAC_PI: f32 = std::f32::consts::PI;
const PHYSAC_DEG2RAD: f32 = PHYSAC_PI / 180.0f32;

// Vector2 type
#[derive(Default, Debug, Copy, Clone, PartialEq)]
struct Vector2 {
    x: f32,
    y: f32,
}

impl Vector2 {
    fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    fn normalized(&self) -> Self {
        let mut length = (self.x * self.x + self.y * self.y).sqrt();

        if length == 0.0 {
            length = 1.0;
        }
        let ilength = 1.0 / length;

        Self {
            x: self.x * ilength,
            y: self.y * ilength,
        }
    }
}

impl std::ops::Sub<Vector2> for Vector2 {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Vector2 {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}

impl std::ops::Add<Vector2> for Vector2 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Vector2 {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}

// Matrix2x2 type (used for polygon shape rotation matrix)
#[derive(Default, Debug, Copy, Clone, PartialEq)]
struct Matrix2x2 {
    m00: f32,
    m01: f32,
    m10: f32,
    m11: f32,
}

impl Matrix2x2 {
    fn from_radians(radians: f32) -> Self {
        let (sin, cos) = (radians.sin(), radians.cos());
        Self {
            m00: cos,
            m01: -sin,
            m10: sin,
            m11: cos,
        }
    }

    fn transpose(other: &Matrix2x2) -> Self {
        Self {
            m00: other.m00,
            m01: other.m10,
            m10: other.m01,
            m11: other.m11,
        }
    }

    fn vector_product(&self, vector: &Vector2) -> Vector2 {
        Vector2 {
            x: self.m00 * vector.x + self.m01 * vector.y,
            y: self.m10 * vector.x + self.m11 * vector.y,
        }
    }
}

#[derive(Default, Debug, Copy, Clone, PartialEq)]
struct PhysicsVertexData {
    vertex_count: usize,                       // Vertex count (positions and normals)
    positions: [Vector2; PHYSAC_MAX_VERTICES], // Vertex positions vectors
    normals: [Vector2; PHYSAC_MAX_VERTICES],   // Vertex normals vectors
}

impl PhysicsVertexData {
    fn new_polygon(radius: f32, sides: usize) -> Self {
        let mut data = Self {
            vertex_count: sides,
            positions: [Vector2::new(0.0, 0.0); PHYSAC_MAX_VERTICES],
            normals: [Vector2::new(0.0, 0.0); PHYSAC_MAX_VERTICES],
        };

        for i in 0..sides {
            data.positions[i].x =
                (360.0 / (sides as f32) * (i as f32) * PHYSAC_DEG2RAD).cos() * radius;
            data.positions[i].y =
                (360.0 / (sides as f32) * (i as f32) * PHYSAC_DEG2RAD).sin() * radius;
        }

        for i in 0..sides {
            let next_index = if (i + 1) < sides { i + 1 } else { 0 };
            let face = data.positions[next_index] - data.positions[i];

            data.normals[i] = Vector2::new(face.y, -face.x).normalized();
        }

        data
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
enum PhysicsShapeType {
    Circle,
    Polygon,
}

impl PhysicsShape {
    fn new_polygon(radius: f32, sides: usize) -> Self {
        Self {
            _type: PhysicsShapeType::Polygon,
            vertexData: PhysicsVertexData::new_polygon(radius, sides),
            radius: radius,
            transform: Matrix2x2::from_radians(0.0),
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
struct PhysicsShape {
    // deleted: body: PhysicsBody, // Physics body reference
    _type: PhysicsShapeType,       // Shape type (circle or polygon)
    vertexData: PhysicsVertexData, // Shape vertices data (used for polygon shapes)
    radius: f32,                   // Shape radius (used for circle shapes)
    transform: Matrix2x2,          // Vertices transform matrix 2x2
}

// Changes: PhysicsBody is now a whole struct, not a pointer to a struct that
// contains a PhysicsShape that in turn contains a pointer to its parent struct,
// no mess please, not for me.
struct PhysicsBody {
    id: usize,            // Unique identifier
    enabled: bool,        // Enabled dynamics state (collisions are calculated anyway)
    position: Vector2,    // Physics body shape pivot
    velocity: Vector2,    // Current linear velocity applied to position
    force: Vector2,       // Current linear force (reset to 0 every step)
    angularVelocity: f32, // Current angular velocity applied to orient
    torque: f32,          // Current angular force (reset to 0 every step)
    orient: f32,          // Rotation in radians
    inertia: f32,         // Moment of inertia
    inverseInertia: f32,  // Inverse value of inertia
    mass: f32,            // Physics body mass
    inverseMass: f32,     // Inverse value of mass
    staticFriction: f32,  // Friction when the body has not movement (0 to 1)
    dynamicFriction: f32, // Friction when the body has movement (0 to 1)
    restitution: f32,     // Restitution coefficient of the body (0 to 1)
    useGravity: bool,     // Apply gravity force to dynamics
    isGrounded: bool,     // Physics grounded on other body state
    freezeOrient: bool,   // Physics rotation constraint
    shape: PhysicsShape,  // Physics body shape information (type, radius, vertices, transform)
}

impl PhysicsBody {
    fn new_polygon(pos: Vector2, radius: f32, sides: usize) -> Self {
        Self {
            id: 0,
            enabled: true,
            position: pos,
            velocity: PHYSAC_VECTOR_ZERO,
            force: PHYSAC_VECTOR_ZERO,
            angularVelocity: 0.0,
            torque: 0.0,
            orient: 0.0,
            inertia: 1.0,
            inverseInertia: 1.0,
            mass: 1.0,
            inverseMass: 1.0,
            staticFriction: 0.0,
            dynamicFriction: 0.0,
            restitution: 0.0,
            useGravity: true,
            isGrounded: false,
            freezeOrient: false,
            shape: PhysicsShape::new_polygon(radius, sides),
        }
    }
}

// PhysicsManifold is a whole struct, not a pointer to a struct
// `PhysicsManifoldData'
struct PhysicsManifold<'a> {
    id: usize,              // Unique identifier
    bodyA: &'a PhysicsBody, // Manifold first physics body reference
    bodyB: &'a PhysicsBody, // Manifold second physics body reference
    penetration: f32,       // Depth of penetration from collision
    normal: Vector2,        // Normal direction vector from 'a' to 'b'
    contacts: [Vector2; 2], // Points of contact during collision
    contactsCount: u32,     // Current collision number of contacts
    restitution: f32,       // Mixed restitution during collision
    dynamicFriction: f32,   // Mixed dynamic friction during collision
    staticFriction: f32,    // Mixed static friction during collision
}

fn min<T: PartialOrd>(a: T, b: T) -> T {
    if a < b {
        a
    } else {
        b
    }
}
fn max<T: PartialOrd>(a: T, b: T) -> T {
    if a > b {
        a
    } else {
        b
    }
}
const PHYSAC_FLT_MAX: f32 = 3.402_823_5e38_f32;
const PHYSAC_EPSILON: f32 = 0.000001f32;
const PHYSAC_K: f32 = 1.0f32 / 3.0f32;
const PHYSAC_VECTOR_ZERO: Vector2 = Vector2 {
    x: 0.0f32,
    y: 0.0f32,
};

const DELTA_TIME: f32 = 1.0 / 60.0 / 10.0 * 1000.0;

struct Clock {
    base_time: Instant, // Offset clock ticks for MONOTONIC clock
    start_time: u128,   // Start time in milliseconds
    current_time: u128, // Current time in milliseconds
}

impl Clock {
    fn new() -> Clock {
        Clock {
            base_time: Instant::now(),
            start_time: 0,
            current_time: 0,
        }
    }

    fn init(&mut self) {
        self.base_time = Instant::now();
        self.start_time = self.get_current_time(); // Get current time in milliseconds
    }

    fn get_current_time(&self) -> u128 {
        self.base_time.elapsed().as_millis()
    }

    fn update(&mut self) {
        self.current_time = self.get_current_time();
    }
}

struct World<'manifold_lifetime> {
    bodies: Vec<Option<PhysicsBody>>, // Physics bodies array
    contacts: Vec<PhysicsManifold<'manifold_lifetime>>, // Physics manifolds array
    physicsBodiesCount: usize,        // Physics world current bodies counter
    physicsManifoldsCount: usize,     // Physics world current manifolds counter
    gravityForce: Vector2,            // Physics world gravity force
    clock: Clock,                     // Physics world clock
}

impl World<'_> {
    fn new() -> World<'static> {
        World {
            bodies: Vec::new(),
            physicsBodiesCount: 0,
            contacts: Vec::new(),
            physicsManifoldsCount: 0,
            gravityForce: Vector2 {
                x: 0.0f32,
                y: 9.81f32,
            },
            clock: Clock::new(),
        }
    }

    fn init_physics(&mut self) {
        self.clock.init();
        eprintln!("[PHYSAC] Physics module initialized successfully\n");
    }

    fn set_gravity(&mut self, x: f32, y: f32) {
        self.gravityForce.x = x;
        self.gravityForce.y = y;
    }

    /// Creates a circle body and returns an index that you'll use for manipulating
    /// the body in the future with World-associated functions.
    fn create_circle_body(&mut self, pos: Vector2, radius: f32, density: f32) -> usize {
        self.create_polygon_body(pos, radius, PHYSAC_DEFAULT_CIRCLE_VERTICES, density)
    }

    /// Creates a polygon body and returns an index that you'll use for manipulating
    /// the body in the future with World-associated functions.
    fn create_polygon_body(
        &mut self,
        pos: Vector2,
        radius: f32,
        sides: usize,
        density: f32,
    ) -> usize {
        let id = match self.find_available_body_index() {
            Some(index) => index,
            None => {
                self.bodies.push(None);
                self.bodies.len() - 1
            }
        };
        let mut body = PhysicsBody::new_polygon(pos, radius, sides);

        let area = 0.0;
        // TODO: Copy the algorithm from CreatePhysicsBodyPolygon
        // from line 497

        // line 533
        body.mass = area * density;
        body.inverseMass = if body.mass != 0.0 {
            1.0 / body.mass
        } else {
            0.0
        };

        // TODO: Translate the algorithm after line 534

        self.bodies[id] = Some(body);

        id
    }

    fn find_available_body_index(&self) -> Option<usize> {
        self.bodies.iter().position(|x| x.is_none())
    }
}

fn main() {
    println!("Hello, world!");
}
