// TURCH Polyglot example: two TURCH blocks inside a JavaScript file.
// Blocks share one TURCH top-level scope, and the surrounding file is untouched.

// @turch
struct Point {
    x: Int,
    y: Int
}

let origin = Point { x: 0, y: 0 }
let label = "origin"
// @endturch

const message = "This line is plain JavaScript.";

// @turch
let shifted = Point { x: origin.x + 10, y: origin.y + 5 }
print(label)
print(shifted.x)
// @endturch

console.log(message);
