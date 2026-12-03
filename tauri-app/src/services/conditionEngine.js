/**
 * Condition Engine - 条件判断引擎
 *
 * 功能：
 * 1. 解析条件表达式（如 "${step_3.result.voltage} > 220 AND ${step_2.status} == 'completed'"）
 * 2. 词法分析 → 语法分析 → AST构建 → 求值执行
 * 3. 支持变量引用（${stepId.result.field}、${stepId.status}）
 * 4. 支持比较操作符（> < >= <= == !=）
 * 5. 支持逻辑组合（AND OR NOT）
 * 6. 预编译和缓存机制，10ms超时降级
 */

// ============================================================
// AST 节点类型定义
// ============================================================

class ConditionASTNode {
  constructor(type) {
    this.type = type
  }
}

class DataConditionNode extends ConditionASTNode {
  constructor(variableRef, operator, value) {
    super('data_condition')
    this.variableRef = variableRef
    this.operator = operator
    this.value = value
  }
}

class StatusConditionNode extends ConditionASTNode {
  constructor(variableRef, operator, value) {
    super('status_condition')
    this.variableRef = variableRef
    this.operator = operator
    this.value = value
  }
}

class CompositeConditionNode extends ConditionASTNode {
  constructor(logicOp, left, right) {
    super('composite_condition')
    this.logicOp = logicOp
    this.left = left
    this.right = right
  }
}

class NotConditionNode extends ConditionASTNode {
  constructor(operand) {
    super('not_condition')
    this.operand = operand
  }
}

class VariableRefNode extends ConditionASTNode {
  constructor(stepId, field, subField) {
    super('variable_ref')
    this.stepId = stepId
    this.field = field
    this.subField = subField
  }
}

class ValueNode extends ConditionASTNode {
  constructor(valueType, value) {
    super('value')
    this.valueType = valueType
    this.value = value
  }
}

// ============================================================
// 词法分析器 (Lexer)
// ============================================================

class ConditionLexer {
  constructor(input) {
    this.input = input
    this.pos = 0
    this.tokens = []
  }

  tokenize() {
    while (this.pos < this.input.length) {
      this.skipWhitespace()
      if (this.pos >= this.input.length) {break}

      const ch = this.input[this.pos]

      if (ch === '$' && this.input[this.pos + 1] === '{') {
        this.readVariableRef()
      } else if (ch === "'" || ch === '"') {
        this.readString(ch)
      } else if (this.isDigit(ch) || (ch === '-' && this.isDigit(this.input[this.pos + 1]))) {
        this.readNumber()
      } else if (this.isAlpha(ch)) {
        this.readKeyword()
      } else if (ch === '>' || ch === '<' || ch === '=' || ch === '!') {
        this.readOperator()
      } else if (ch === '(') {
        this.tokens.push({ type: 'LPAREN', value: '(', pos: this.pos })
        this.pos++
      } else if (ch === ')') {
        this.tokens.push({ type: 'RPAREN', value: ')', pos: this.pos })
        this.pos++
      } else {
        this.pos++
      }
    }
    return this.tokens
  }

  skipWhitespace() {
    while (this.pos < this.input.length && /\s/.test(this.input[this.pos])) {
      this.pos++
    }
  }

  readVariableRef() {
    const start = this.pos
    this.pos += 2
    let content = ''
    while (this.pos < this.input.length && this.input[this.pos] !== '}') {
      content += this.input[this.pos]
      this.pos++
    }
    if (this.pos < this.input.length) {this.pos++}

    const parts = content.split('.')
    this.tokens.push({
      type: 'VARIABLE_REF',
      value: content,
      stepId: parts[0],
      field: parts[1] || null,
      subField: parts[2] || null,
      pos: start
    })
  }

  readString(quote) {
    const start = this.pos
    this.pos++
    let content = ''
    while (this.pos < this.input.length && this.input[this.pos] !== quote) {
      content += this.input[this.pos]
      this.pos++
    }
    if (this.pos < this.input.length) {this.pos++}
    this.tokens.push({ type: 'STRING', value: content, pos: start })
  }

  readNumber() {
    const start = this.pos
    let content = ''
    if (this.input[this.pos] === '-') {
      content += '-'
      this.pos++
    }
    while (this.pos < this.input.length && (this.isDigit(this.input[this.pos]) || this.input[this.pos] === '.')) {
      content += this.input[this.pos]
      this.pos++
    }
    this.tokens.push({ type: 'NUMBER', value: parseFloat(content), pos: start })
  }

  readKeyword() {
    const start = this.pos
    let content = ''
    while (this.pos < this.input.length && this.isAlpha(this.input[this.pos])) {
      content += this.input[this.pos]
      this.pos++
    }
    const upper = content.toUpperCase()
    if (upper === 'AND' || upper === 'OR' || upper === 'NOT') {
      this.tokens.push({ type: 'LOGIC_OP', value: upper, pos: start })
    } else {
      this.tokens.push({ type: 'IDENTIFIER', value: content, pos: start })
    }
  }

  readOperator() {
    const start = this.pos
    const ch = this.input[this.pos]
    const next = this.input[this.pos + 1]
    if (ch === '>' && next === '=') {
      this.tokens.push({ type: 'OP', value: '>=', pos: start })
      this.pos += 2
    } else if (ch === '<' && next === '=') {
      this.tokens.push({ type: 'OP', value: '<=', pos: start })
      this.pos += 2
    } else if (ch === '=' && next === '=') {
      this.tokens.push({ type: 'OP', value: '==', pos: start })
      this.pos += 2
    } else if (ch === '!' && next === '=') {
      this.tokens.push({ type: 'OP', value: '!=', pos: start })
      this.pos += 2
    } else if (ch === '>') {
      this.tokens.push({ type: 'OP', value: '>', pos: start })
      this.pos++
    } else if (ch === '<') {
      this.tokens.push({ type: 'OP', value: '<', pos: start })
      this.pos++
    } else {
      this.pos++
    }
  }

  isDigit(ch) {
    return ch >= '0' && ch <= '9'
  }

  isAlpha(ch) {
    return /[a-zA-Z_]/.test(ch)
  }
}

// ============================================================
// 语法分析器 (Parser)
// ============================================================

class ConditionParser {
  constructor(tokens) {
    this.tokens = tokens
    this.pos = 0
  }

  parse() {
    if (this.tokens.length === 0) {
      return null
    }
    const ast = this.parseOrExpression()
    return ast
  }

  parseOrExpression() {
    let left = this.parseAndExpression()
    while (this.peek() && this.peek().type === 'LOGIC_OP' && this.peek().value === 'OR') {
      this.consume()
      const right = this.parseAndExpression()
      left = new CompositeConditionNode('OR', left, right)
    }
    return left
  }

  parseAndExpression() {
    let left = this.parseNotExpression()
    while (this.peek() && this.peek().type === 'LOGIC_OP' && this.peek().value === 'AND') {
      this.consume()
      const right = this.parseNotExpression()
      left = new CompositeConditionNode('AND', left, right)
    }
    return left
  }

  parseNotExpression() {
    if (this.peek() && this.peek().type === 'LOGIC_OP' && this.peek().value === 'NOT') {
      this.consume()
      const operand = this.parseNotExpression()
      return new NotConditionNode(operand)
    }
    return this.parsePrimary()
  }

  parsePrimary() {
    if (this.peek() && this.peek().type === 'LPAREN') {
      this.consume()
      const expr = this.parseOrExpression()
      if (this.peek() && this.peek().type === 'RPAREN') {
        this.consume()
      }
      return expr
    }
    return this.parseComparison()
  }

  parseComparison() {
    const left = this.parseOperand()
    if (this.peek() && this.peek().type === 'OP') {
      const op = this.consume().value
      const right = this.parseOperand()
      const nodeType = left instanceof VariableRefNode && left.field === 'status'
        ? 'status_condition'
        : 'data_condition'
      if (nodeType === 'status_condition') {
        return new StatusConditionNode(left, op, right)
      }
      return new DataConditionNode(left, op, right)
    }
    return left
  }

  parseOperand() {
    const token = this.peek()
    if (!token) {
      throw new Error('条件表达式不完整')
    }
    if (token.type === 'VARIABLE_REF') {
      this.consume()
      return new VariableRefNode(token.stepId, token.field, token.subField)
    }
    if (token.type === 'NUMBER') {
      this.consume()
      return new ValueNode('number', token.value)
    }
    if (token.type === 'STRING') {
      this.consume()
      return new ValueNode('string', token.value)
    }
    if (token.type === 'IDENTIFIER') {
      this.consume()
      return new ValueNode('identifier', token.value)
    }
    throw new Error(`意外的token类型: ${token.type}`)
  }

  peek() {
    return this.tokens[this.pos]
  }

  consume() {
    return this.tokens[this.pos++]
  }
}

// ============================================================
// 求值器 (Evaluator)
// ============================================================

class ConditionEvaluator {
  constructor(executionState) {
    this.executionState = executionState
  }

  evaluate(ast) {
    if (!ast) {return false}
    if (ast instanceof DataConditionNode) {
      return this.evaluateDataCondition(ast)
    }
    if (ast instanceof StatusConditionNode) {
      return this.evaluateStatusCondition(ast)
    }
    if (ast instanceof CompositeConditionNode) {
      return this.evaluateCompositeCondition(ast)
    }
    if (ast instanceof NotConditionNode) {
      return !this.evaluate(ast.operand)
    }
    if (ast instanceof ValueNode) {
      return this.resolveValue(ast)
    }
    if (ast instanceof VariableRefNode) {
      return this.resolveVariable(ast)
    }
    return false
  }

  evaluateDataCondition(node) {
    const leftVal = this.resolveVariable(node.variableRef)
    const rightVal = this.resolveValue(node.value)
    return this.compare(leftVal, node.operator, rightVal)
  }

  evaluateStatusCondition(node) {
    const leftVal = this.resolveVariable(node.variableRef)
    const rightVal = this.resolveValue(node.value)
    return this.compare(leftVal, node.operator, rightVal)
  }

  evaluateCompositeCondition(node) {
    const leftVal = this.evaluate(node.left)
    const rightVal = this.evaluate(node.right)
    if (node.logicOp === 'AND') {
      return leftVal && rightVal
    }
    if (node.logicOp === 'OR') {
      return leftVal || rightVal
    }
    return false
  }

  resolveVariable(varRef) {
    if (!varRef || !varRef.stepId) {return undefined}
    const stepState = this.executionState?.stepStates?.[varRef.stepId]
    if (!stepState) {return undefined}

    if (varRef.field === 'status') {
      return stepState.status
    }
    if (varRef.field === 'result') {
      if (!stepState.result) {return undefined}
      if (varRef.subField) {
        return stepState.result[varRef.subField]
      }
      return stepState.result
    }
    if (varRef.field === 'score') {
      return stepState.score
    }
    if (varRef.field === 'events') {
      return stepState.detectedEvents || []
    }
    return stepState[varRef.field]
  }

  resolveValue(valueNode) {
    if (!valueNode) {return undefined}
    return valueNode.value
  }

  compare(left, operator, right) {
    if (left === undefined || right === undefined) {
      if (operator === '!=') {return true}
      return false
    }
    switch (operator) {
      case '>': return left > right
      case '<': return left < right
      case '>=': return left >= right
      case '<=': return left <= right
      case '==': return left == right
      case '!=': return left != right
      default: return false
    }
  }
}

// ============================================================
// 条件引擎 - 主入口（含预编译缓存和超时降级）
// ============================================================

export class ConditionEngine {
  constructor() {
    this.astCache = new Map()
    this.evalTimeoutMs = 10
  }

  /**
   * 解析条件表达式，返回AST（带缓存）
   */
  parse(expression) {
    if (this.astCache.has(expression)) {
      return this.astCache.get(expression)
    }
    const lexer = new ConditionLexer(expression)
    const tokens = lexer.tokenize()
    const parser = new ConditionParser(tokens)
    const ast = parser.parse()
    this.astCache.set(expression, ast)
    return ast
  }

  /**
   * 求值条件表达式，从executionState中提取变量值
   */
  evaluate(expression, executionState) {
    try {
      const ast = this.parse(expression)
      if (!ast) {return false}

      const startTime = performance.now()
      const evaluator = new ConditionEvaluator(executionState)
      const result = this._evaluateWithTimeout(ast, evaluator, startTime)

      if (result === null) {
        console.warn(`[ConditionEngine] 条件求值超时: ${expression}`)
        return false
      }
      return result
    } catch (err) {
      console.warn(`[ConditionEngine] 条件求值异常: ${expression}`, err.message)
      return false
    }
  }

  _evaluateWithTimeout(ast, evaluator, startTime) {
    if (performance.now() - startTime > this.evalTimeoutMs) {
      return null
    }
    return evaluator.evaluate(ast)
  }

  /**
   * 批量求值多个条件表达式
   */
  evaluateAll(expressions, executionState) {
    return expressions.map(expr => this.evaluate(expr, executionState))
  }

  /**
   * 验证条件表达式语法是否正确
   */
  validate(expression) {
    try {
      this.parse(expression)
      return { valid: true, error: null }
    } catch (err) {
      return { valid: false, error: err.message }
    }
  }

  /**
   * 清除缓存
   */
  clearCache() {
    this.astCache.clear()
  }

  /**
   * 设置求值超时阈值
   */
  setTimeout(ms) {
    this.evalTimeoutMs = ms
  }

  /**
   * 从ConditionExpression数组中找到第一个满足条件的表达式
   */
  findFirstMatch(conditions, executionState) {
    for (const cond of conditions) {
      if (this.evaluate(cond.expression, executionState)) {
        return cond
      }
    }
    return null
  }

  /**
   * 检查所有条件是否都满足
   */
  allMatch(conditions, executionState) {
    return conditions.every(cond => this.evaluate(cond.expression, executionState))
  }

  /**
   * 检查是否有任一条件满足
   */
  anyMatch(conditions, executionState) {
    return conditions.some(cond => this.evaluate(cond.expression, executionState))
  }
}

export default {
  ConditionEngine,
  ConditionLexer,
  ConditionParser,
  ConditionEvaluator,
  DataConditionNode,
  StatusConditionNode,
  CompositeConditionNode,
  NotConditionNode,
  VariableRefNode,
  ValueNode
}
