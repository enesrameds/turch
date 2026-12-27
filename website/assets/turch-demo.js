/*
 * TURCH browser demo — a deliberately small interpreter for the
 * website playground. It is NOT the Rust compiler/interpreter: it has no
 * static checker and uses JavaScript numbers instead of checked i64/f64.
 * It runs entirely in the browser and makes no network requests.
 */
(function (root) {
  "use strict";

  const KEYWORDS = new Set([
    "let", "fn", "return", "if", "else", "for", "in", "while",
    "break", "continue", "true", "false", "struct"
  ]);

  class DemoError extends Error {
    constructor(message, position) {
      super(message);
      this.name = "DemoError";
      this.position = position;
    }
  }

  function isLetter(ch) {
    return /[\p{L}_]/u.test(ch);
  }

  function isDigit(ch) {
    return ch >= "0" && ch <= "9";
  }

  function isIdentPart(ch) {
    return /[\p{L}\p{N}_]/u.test(ch);
  }

  function tokenize(source) {
    const tokens = [];
    let i = 0;

    function push(kind, value, start, end) {
      tokens.push({ kind, value, start, end });
    }

    while (i < source.length) {
      const ch = source[i];

      if (/\s/.test(ch)) {
        i += 1;
        continue;
      }

      if (ch === "/" && source[i + 1] === "/") {
        while (i < source.length && source[i] !== "\n") i += 1;
        continue;
      }

      if (ch === "/" && source[i + 1] === "*") {
        const start = i;
        i += 2;
        let depth = 1;
        while (i < source.length && depth > 0) {
          if (source.startsWith("/*", i)) {
            depth += 1;
            i += 2;
          } else if (source.startsWith("*/", i)) {
            depth -= 1;
            i += 2;
          } else {
            i += 1;
          }
        }
        if (depth !== 0) throw new DemoError("Unterminated block comment", start);
        continue;
      }

      if (ch === '"') {
        const start = i;
        i += 1;
        let value = "";
        let closed = false;
        while (i < source.length) {
          const c = source[i];
          if (c === '"') {
            i += 1;
            closed = true;
            break;
          }
          if (c === "\n" || c === "\r") {
            throw new DemoError("Unterminated string literal", start);
          }
          if (c === "\\") {
            const escapeStart = i;
            i += 1;
            const escaped = source[i];
            const map = { n: "\n", r: "\r", t: "\t", "\\": "\\", '"': '"' };
            if (!(escaped in map)) {
              throw new DemoError("Invalid escape sequence", escapeStart);
            }
            value += map[escaped];
            i += 1;
          } else {
            value += c;
            i += 1;
          }
        }
        if (!closed) throw new DemoError("Unterminated string literal", start);
        push("string", value, start, i);
        continue;
      }

      if (isDigit(ch)) {
        const start = i;
        while (i < source.length && isDigit(source[i])) i += 1;
        let kind = "int";
        if (source[i] === "." && isDigit(source[i + 1])) {
          kind = "float";
          i += 1;
          while (i < source.length && isDigit(source[i])) i += 1;
        }
        const text = source.slice(start, i);
        push(kind, kind === "int" ? parseInt(text, 10) : parseFloat(text), start, i);
        continue;
      }

      if (isLetter(ch)) {
        const start = i;
        while (i < source.length && isIdentPart(source[i])) i += 1;
        const text = source.slice(start, i);
        push(KEYWORDS.has(text) ? "keyword" : "ident", text, start, i);
        continue;
      }

      const two = source.slice(i, i + 2);
      if (["->", "..", "==", "!=", "<=", ">=", "&&", "||"].includes(two)) {
        push("punct", two, i, i + 2);
        i += 2;
        continue;
      }

      if ("(){}:,;=+-*/%<>!".includes(ch)) {
        if (ch === ";") {
          throw new DemoError("Semicolons are not valid TURCH syntax", i);
        }
        push("punct", ch, i, i + 1);
        i += 1;
        continue;
      }

      throw new DemoError("Invalid character `" + ch + "`", i);
    }

    push("eof", "<end of file>", i, i);
    return tokens;
  }

  class Parser {
    constructor(tokens) {
      this.tokens = tokens;
      this.index = 0;
    }

    current() {
      return this.tokens[this.index];
    }

    advance() {
      const token = this.current();
      if (token.kind !== "eof") this.index += 1;
      return token;
    }

    match(kind, value) {
      const token = this.current();
      if (token.kind === kind && (value === undefined || token.value === value)) {
        return this.advance();
      }
      return null;
    }

    check(kind, value) {
      const token = this.current();
      return token.kind === kind && (value === undefined || token.value === value);
    }

    expect(kind, value, description) {
      const token = this.match(kind, value);
      if (!token) {
        const found = this.current();
        const what = description || "'" + value + "'";
        throw new DemoError(
          "Expected " + what + ", found " + found.value,
          found.start
        );
      }
      return token;
    }

    expectIdent(description) {
      const token = this.current();
      if (token.kind !== "ident") {
        throw new DemoError("Expected " + description, token.start);
      }
      return this.advance();
    }

    parseProgram() {
      const items = [];
      while (!this.check("eof")) {
        if (this.check("keyword", "fn")) items.push(this.parseFunction());
        else if (this.check("keyword", "struct")) {
          const token = this.current();
          throw new DemoError(
            "Structures are not implemented in this demo",
            token.start
          );
        } else {
          const statement = this.parseStatement();
          items.push({ type: "topStatement", statement });
        }
      }
      return items;
    }

    parseFunction() {
      const start = this.expect("keyword", "fn", "'fn'");
      const name = this.expectIdent("a function name");
      this.expect("punct", "(", "'('");
      const params = [];
      if (!this.check("punct", ")")) {
        for (;;) {
          const paramName = this.expectIdent("a parameter name");
          this.expect("punct", ":", "':'");
          const type = this.expectIdent("a type name");
          params.push({ name: paramName.value, type: type.value });
          if (!this.match("punct", ",")) break;
          if (this.check("punct", ")")) break;
        }
      }
      this.expect("punct", ")", "')'");
      this.expect("punct", "->", "'->'");
      const returnType = this.expectIdent("a return type");
      const body = this.parseBlock();
      return {
        type: "function",
        name: name.value,
        params,
        returnType: returnType.value,
        body,
        position: start.start
      };
    }

    parseBlock() {
      this.expect("punct", "{", "'{'");
      const statements = [];
      while (!this.check("punct", "}") && !this.check("eof")) {
        if (this.check("keyword", "fn")) {
          const token = this.current();
          throw new DemoError(
            "Functions can only be declared at the top level in this demo",
            token.start
          );
        }
        statements.push(this.parseStatement());
      }
      this.expect("punct", "}", "'}'");
      return { type: "block", statements };
    }

    parseStatement() {
      if (this.check("keyword", "let")) {
        const token = this.advance();
        const name = this.expectIdent("a variable name");
        let type = null;
        if (this.match("punct", ":")) type = this.expectIdent("a type name").value;
        this.expect("punct", "=", "'='");
        const value = this.parseExpression();
        return { type: "let", name: name.value, declaredType: type, value, position: token.start };
      }

      if (this.check("keyword", "if")) return this.parseIf();

      if (this.check("keyword", "while")) {
        const token = this.advance();
        const condition = this.parseExpression();
        const body = this.parseBlock();
        return { type: "while", condition, body, position: token.start };
      }

      if (this.check("keyword", "for")) {
        const token = this.advance();
        const name = this.expectIdent("a loop variable name");
        this.expect("keyword", "in", "'in'");
        const start = this.parseExpression();
        this.expect("punct", "..", "'..'");
        const end = this.parseExpression();
        const body = this.parseBlock();
        return {
          type: "for",
          name: name.value,
          start,
          end,
          body,
          position: token.start
        };
      }

      if (this.check("keyword", "return")) {
        const token = this.advance();
        const hasValue = !this.check("punct", "}") && !this.check("eof");
        const value = hasValue ? this.parseExpression() : null;
        return { type: "return", value, position: token.start };
      }

      if (this.check("keyword", "break")) {
        const token = this.advance();
        return { type: "break", position: token.start };
      }

      if (this.check("keyword", "continue")) {
        const token = this.advance();
        return { type: "continue", position: token.start };
      }

      const expression = this.parseExpression();
      if (this.match("punct", "=")) {
        if (expression.type !== "variable") {
          throw new DemoError("Invalid assignment target", expression.position);
        }
        const value = this.parseExpression();
        return {
          type: "assign",
          name: expression.name,
          value,
          position: expression.position
        };
      }
      return { type: "expression", expression, position: expression.position };
    }

    parseIf() {
      const token = this.expect("keyword", "if", "'if'");
      const condition = this.parseExpression();
      const thenBranch = this.parseBlock();
      let elseBranch = null;
      if (this.match("keyword", "else")) {
        if (this.check("keyword", "if")) {
          elseBranch = this.parseIf();
        } else {
          elseBranch = this.parseBlock();
        }
      }
      return {
        type: "if",
        condition,
        thenBranch,
        elseBranch,
        position: token.start
      };
    }

    parseExpression() {
      return this.parseBinary(0);
    }

    parseBinary(minPrecedence) {
      const precedences = {
        "||": 1, "&&": 2,
        "==": 3, "!=": 3,
        "<": 4, "<=": 4, ">": 4, ">=": 4,
        "+": 5, "-": 5,
        "*": 6, "/": 6, "%": 6
      };
      let left = this.parseUnary();

      for (;;) {
        const token = this.current();
        if (token.kind !== "punct") break;
        const precedence = precedences[token.value];
        if (precedence === undefined || precedence < minPrecedence) break;
        const operator = this.advance().value;
        const right = this.parseBinary(precedence + 1);
        left = {
          type: "binary",
          operator,
          left,
          right,
          position: left.position
        };
      }
      return left;
    }

    parseUnary() {
      if (this.check("punct", "-") || this.check("punct", "!")) {
        const token = this.advance();
        const operand = this.parseUnary();
        return {
          type: "unary",
          operator: token.value,
          operand,
          position: token.start
        };
      }
      return this.parsePrimary();
    }

    parsePrimary() {
      const token = this.current();
      if (token.kind === "int" || token.kind === "float") {
        this.advance();
        return {
          type: "literal",
          valueType: token.kind === "int" ? "Int" : "Float",
          value: token.value,
          position: token.start
        };
      }
      if (token.kind === "string") {
        this.advance();
        return {
          type: "literal",
          valueType: "String",
          value: token.value,
          position: token.start
        };
      }
      if (token.kind === "keyword" && (token.value === "true" || token.value === "false")) {
        this.advance();
        return {
          type: "literal",
          valueType: "Bool",
          value: token.value === "true",
          position: token.start
        };
      }
      if (token.kind === "ident") {
        this.advance();
        if (this.check("punct", "(")) {
          this.advance();
          const args = [];
          if (!this.check("punct", ")")) {
            for (;;) {
              args.push(this.parseExpression());
              if (!this.match("punct", ",")) break;
              if (this.check("punct", ")")) break;
            }
          }
          this.expect("punct", ")", "')'");
          return {
            type: "call",
            name: token.value,
            args,
            position: token.start
          };
        }
        return { type: "variable", name: token.value, position: token.start };
      }
      if (token.kind === "punct" && token.value === "(") {
        this.advance();
        const expression = this.parseExpression();
        this.expect("punct", ")", "')'");
        return expression;
      }
      throw new DemoError("Expected an expression", token.start);
    }
  }

  function value(type, data) {
    return { type, value: data };
  }

  const VOID = value("Void", null);

  function typeName(v) {
    return v.type;
  }

  function isNumber(v) {
    return v.type === "Int" || v.type === "Float";
  }

  function sameType(a, b) {
    return a.type === b.type;
  }

  class Interpreter {
    constructor(output) {
      this.scopes = [new Map()];
      this.functions = new Map();
      this.output = output;
      this.depth = 0;
    }

    declare(name, v) {
      this.scopes[this.scopes.length - 1].set(name, v);
    }

    lookup(name) {
      for (let i = this.scopes.length - 1; i >= 0; i -= 1) {
        if (this.scopes[i].has(name)) return this.scopes[i].get(name);
      }
      return null;
    }

    assign(name, v, position) {
      for (let i = this.scopes.length - 1; i >= 0; i -= 1) {
        if (this.scopes[i].has(name)) {
          const existing = this.scopes[i].get(name);
          if (existing.type !== v.type) {
            throw new DemoError(
              "Cannot assign `" + v.type + "` to `" + name + "` which is `" + existing.type + "`",
              position
            );
          }
          this.scopes[i].set(name, v);
          return;
        }
      }
      throw new DemoError("Undefined variable `" + name + "`", position);
    }

    collectFunctions(items) {
      for (const item of items) {
        if (item.type !== "function") continue;
        if (item.name === "print") {
          throw new DemoError("`print` cannot be redeclared", item.position);
        }
        if (this.functions.has(item.name)) {
          throw new DemoError("Duplicate function `" + item.name + "`", item.position);
        }
        this.functions.set(item.name, item);
      }
    }

    execute(items) {
      for (const item of items) {
        if (item.type !== "topStatement") continue;
        const flow = this.executeStatement(item.statement);
        if (flow.kind === "return") throw new DemoError("`return` outside a function", flow.position);
        if (flow.kind === "break") throw new DemoError("`break` outside a loop", flow.position);
        if (flow.kind === "continue") throw new DemoError("`continue` outside a loop", flow.position);
      }
    }

    executeBlock(block) {
      this.scopes.push(new Map());
      let flow = { kind: "normal" };
      for (const statement of block.statements) {
        flow = this.executeStatement(statement);
        if (flow.kind !== "normal") break;
      }
      this.scopes.pop();
      return flow;
    }

    executeStatement(statement) {
      switch (statement.type) {
        case "let": {
          const v = this.evaluate(statement.value);
          if (v.type === "Void") {
            throw new DemoError("Variable `" + statement.name + "` cannot hold Void", statement.position);
          }
          if (statement.declaredType && statement.declaredType !== v.type) {
            throw new DemoError(
              "Type mismatch: expected `" + statement.declaredType + "`, found `" + v.type + "`",
              statement.position
            );
          }
          this.declare(statement.name, v);
          return { kind: "normal" };
        }
        case "assign": {
          const v = this.evaluate(statement.value);
          if (v.type === "Void") {
            throw new DemoError("Cannot assign a Void value", statement.position);
          }
          this.assign(statement.name, v, statement.position);
          return { kind: "normal" };
        }
        case "if": {
          const condition = this.evaluateBool(statement.condition, "if condition");
          if (condition) return this.executeBlock(statement.thenBranch);
          if (statement.elseBranch) return this.executeStatement(statement.elseBranch);
          return { kind: "normal" };
        }
        case "while": {
          for (;;) {
            if (!this.evaluateBool(statement.condition, "while condition")) break;
            const flow = this.executeBlock(statement.body);
            if (flow.kind === "break") break;
            if (flow.kind === "return") return flow;
          }
          return { kind: "normal" };
        }
        case "for": {
          const start = this.evaluate(statement.start);
          const end = this.evaluate(statement.end);
          if (start.type !== "Int" || end.type !== "Int") {
            throw new DemoError("For-loop bounds must be Int", statement.position);
          }
          let current = start.value;
          while (current < end.value) {
            this.scopes.push(new Map());
            this.declare(statement.name, value("Int", current));
            let flow = { kind: "normal" };
            for (const child of statement.body.statements) {
              flow = this.executeStatement(child);
              if (flow.kind !== "normal") break;
            }
            this.scopes.pop();
            if (flow.kind === "break") break;
            if (flow.kind === "return") return flow;
            current += 1;
          }
          return { kind: "normal" };
        }
        case "return": {
          const v = statement.value ? this.evaluate(statement.value) : VOID;
          return { kind: "return", value: v, position: statement.position };
        }
        case "break":
          return { kind: "break", position: statement.position };
        case "continue":
          return { kind: "continue", position: statement.position };
        case "expression":
          this.evaluate(statement.expression);
          return { kind: "normal" };
        default:
          throw new DemoError("Unknown statement", statement.position);
      }
    }

    evaluateBool(expression, context) {
      const v = this.evaluate(expression);
      if (v.type !== "Bool") {
        throw new DemoError(context + " must be Bool", expression.position);
      }
      return v.value;
    }

    evaluate(expression) {
      switch (expression.type) {
        case "literal":
          return value(expression.valueType, expression.value);
        case "variable": {
          const v = this.lookup(expression.name);
          if (!v) throw new DemoError("Undefined variable `" + expression.name + "`", expression.position);
          return v;
        }
        case "unary": {
          const v = this.evaluate(expression.operand);
          if (expression.operator === "-") {
            if (!isNumber(v)) throw new DemoError("Unary `-` expects a number", expression.position);
            return value(v.type, -v.value);
          }
          if (v.type !== "Bool") throw new DemoError("`!` expects Bool", expression.position);
          return value("Bool", !v.value);
        }
        case "binary": {
          if (expression.operator === "&&" || expression.operator === "||") {
            const left = this.evaluateBool(expression.left, "Logical operand");
            if (expression.operator === "&&" && !left) return value("Bool", false);
            if (expression.operator === "||" && left) return value("Bool", true);
            return value("Bool", this.evaluateBool(expression.right, "Logical operand"));
          }
          const left = this.evaluate(expression.left);
          const right = this.evaluate(expression.right);
          return this.applyBinary(expression.operator, left, right, expression.position);
        }
        case "call":
          return this.call(expression);
        default:
          throw new DemoError("Unknown expression", expression.position);
      }
    }

    applyBinary(operator, left, right, position) {
      const op = operator;

      if (op === "+" && left.type === "String" && right.type === "String") {
        return value("String", left.value + right.value);
      }

      const numeric = isNumber(left) && isNumber(right) && sameType(left, right);

      if (op === "+" && numeric) return value(left.type, left.value + right.value);
      if (op === "-" && numeric) return value(left.type, left.value - right.value);
      if (op === "*" && numeric) return value(left.type, left.value * right.value);
      if (op === "/" && numeric) {
        if (right.value === 0) throw new DemoError("Division by zero", position);
        const result = left.value / right.value;
        return value(left.type, left.type === "Int" ? Math.trunc(result) : result);
      }
      if (op === "%") {
        if (left.type !== "Int" || right.type !== "Int") {
          throw new DemoError("`%` expects two Int values", position);
        }
        if (right.value === 0) throw new DemoError("Division by zero", position);
        return value("Int", left.value % right.value);
      }

      if (op === "==" || op === "!=") {
        if (!sameType(left, right)) {
          throw new DemoError("Cannot compare `" + left.type + "` with `" + right.type + "`", position);
        }
        return value("Bool", op === "==" ? left.value === right.value : left.value !== right.value);
      }

      if (["<", "<=", ">", ">="].includes(op)) {
        const ordered = isNumber(left) && sameType(left, right) || left.type === "String" && right.type === "String";
        if (!ordered) {
          throw new DemoError("Invalid ordering comparison", position);
        }
        const a = left.value;
        const b = right.value;
        if (op === "<") return value("Bool", a < b);
        if (op === "<=") return value("Bool", a <= b);
        if (op === ">") return value("Bool", a > b);
        return value("Bool", a >= b);
      }

      throw new DemoError(
        "Operator `" + op + "` is not defined for `" + left.type + "` and `" + right.type + "`",
        position
      );
    }

    call(expression) {
      const args = expression.args.map((arg) => this.evaluate(arg));

      if (expression.name === "print") {
        if (args.length !== 1) throw new DemoError("`print` expects one argument", expression.position);
        if (args[0].type === "Void") throw new DemoError("Cannot print Void", expression.position);
        this.output(render(args[0]));
        return VOID;
      }

      const fn = this.functions.get(expression.name);
      if (!fn) throw new DemoError("Undefined function `" + expression.name + "`", expression.position);
      if (args.length !== fn.params.length) {
        throw new DemoError(
          "Function `" + fn.name + "` expects " + fn.params.length + " arguments",
          expression.position
        );
      }
      if (this.depth >= 32) {
        throw new DemoError("Maximum call depth exceeded (32)", expression.position);
      }

      const savedScopes = this.scopes;
      this.scopes = [new Map()];
      fn.params.forEach((param, index) => {
        const supplied = args[index];
        if (param.type !== supplied.type) {
          throw new DemoError(
            "Argument " + index + " of `" + fn.name + "` expects `" + param.type + "`, found `" + supplied.type + "`",
            expression.position
          );
        }
        this.declare(param.name, supplied);
      });

      this.depth += 1;
      let flow;
      try {
        flow = this.executeBlock(fn.body);
      } finally {
        this.depth -= 1;
        this.scopes = savedScopes;
      }

      if (flow.kind === "return") return flow.value;
      if (fn.returnType === "Void") return VOID;
      return VOID; // The demo has no static missing-return analysis.
    }
  }

  function render(v) {
    if (v.type === "Int") return String(v.value);
    if (v.type === "Float") {
      if (Number.isFinite(v.value) && Number.isInteger(v.value)) return v.value.toFixed(1);
      return String(v.value);
    }
    if (v.type === "String") return v.value;
    if (v.type === "Bool") return v.value ? "true" : "false";
    return "void";
  }

  function locate(source, position) {
    const upTo = source.slice(0, position);
    const lines = upTo.split("\n");
    return { line: lines.length, column: lines[lines.length - 1].length + 1 };
  }

  function run(source) {
    const lines = [];
    const output = (text) => lines.push(text);
    try {
      const tokens = tokenize(source);
      const program = new Parser(tokens).parseProgram();
      const interpreter = new Interpreter(output);
      interpreter.collectFunctions(program);
      interpreter.execute(program);
      return { output: lines.length ? lines.join("\n") + "\n" : "", error: null };
    } catch (error) {
      const position = error instanceof DemoError ? error.position : 0;
      const { line, column } = locate(source, position);
      const message =
        error instanceof DemoError ? error.message : "Internal demo error: " + error.message;
      return {
        output: lines.length ? lines.join("\n") + "\n" : "",
        error: "error[DEMO]: " + message + "\n  --> demo.turch:" + line + ":" + column
      };
    }
  }

  root.TURCH_DEMO = { run };
})(typeof window !== "undefined" ? window : globalThis);
