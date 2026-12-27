// Inventory report: JavaScript data and callbacks, TURCH processing.
const products = [
    { name: "keyboard", price: 40, stock: 3 },
    { name: "mouse", price: 20, stock: 0 },
    { name: "monitor", price: 200, stock: 2 },
];

function inStock(product) { return product.stock > 0 }

// @turch
let total = 0
for product in products {
    if inStock(product) {
        total = total + product.price * product.stock
    }
}
let summary = "in stock value: " + total as String
// @endturch

console.log(summary);