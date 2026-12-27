// Typed pipeline: TypeScript types meet TURCH values.
interface Measurement {
    label: string;
    values: number[];
}

const measurement: Measurement = { label: "temps", values: [18, 21, 25] };

// @turch
let count = 3
let first = measurement.values[0]
// @endturch

const average: number = (measurement.values[0] + measurement.values[1] + measurement.values[2]) / count;
console.log(`${measurement.label}: first=${first} average=${average}`);