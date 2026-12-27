// TURCH Polyglot JavaScript example.
// Run with: turch polyglot run polyglot/examples/shared.js
//
// TURCH and JavaScript share values in both directions. Values cross as JSON
// copies, and TURCH functions become callable JavaScript wrappers.

const user = { name: "Enes", age: 17 };
const hostValue = 20;

// @turch
let greeting = "Hello " + user.name;
let nextAge = user.age + 1;
let total = hostValue + nextAge;

fn describe(label: String, value: Int) -> String {
    return label + "=" + value as String
}
// @endturch

console.log(greeting);
console.log(describe("total", total));

// TURCH keeps its bindings across blocks.
// @turch
total = total + 1;
// @endturch

console.log("after second block:", total);
