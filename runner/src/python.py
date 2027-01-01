"""The side of Python: runs the units of a project and asks the runner for everything that is not of the language.

One message of JSON in each line. The runner says what to `do`, and while it is done this side can `ask`; each side answers what it is asked for before going on, so one can be
inside of another. An object of ours travels as its number, {"o": 3}; one of Python, as {"p": 3}."""
import ast
import asyncio
import builtins
import datetime
import importlib.abc
import importlib.util
import inspect
import io
import json
import math
import os
import sys

_in, _out = sys.stdin.buffer, os.fdopen(os.dup(1), "wb")
# What a script writes on the screen goes nowhere, as in TestComplete.
os.dup2(os.open(os.devnull, os.O_WRONLY), 1)
sys.stdin, sys.stdout, sys.stderr = io.StringIO(), open(os.devnull, "w"), open(os.devnull, "w")
_put, _repr = object.__setattr__, repr
_units, _own, _gone, _names = {}, {}, [], {}
_stopped, _depth = False, 0


class COMException(Exception):
    """What goes wrong in something of the runner."""


class _Stop(BaseException):
    """The run is over."""


def _send(message):
    if _gone:
        message["gone"], _gone[:] = _gone[:], []
    _out.write(json.dumps(message, allow_nan=False).encode() + b"\n")
    _out.flush()


def _give(v):
    if v is None or isinstance(v, (bool, str)):
        return v
    if isinstance(v, int):
        return v if -(2**63) <= v < 2**63 else float(v)
    if isinstance(v, float):
        return v if v == v and abs(v) != float("inf") else {"f": str(v)}
    if isinstance(v, datetime.datetime):
        return {"d": _days((v.replace(tzinfo=None) - _ZERO) / _DAY)}
    if isinstance(v, datetime.date):
        return {"d": float((v - _ZERO.date()).days)}
    if isinstance(v, (list, tuple)):
        return {"l": [_give(x) for x in v]}
    if isinstance(v, _Member):
        return _give(_value(v))
    if isinstance(v, _Object):
        return {"o": v._number}
    _own[id(v)] = v
    return {"p": id(v), "t": _said(v)}


_ZERO, _DAY = datetime.datetime(1899, 12, 30), datetime.timedelta(days=1)


def _days(n):
    """Before the first day, the whole part is negative and the time still goes forward: -1.25 is the 29th at 6:00."""
    return n if n >= 0 else 2 * math.floor(n) - n


def _read(v):
    if not isinstance(v, dict):
        return v
    if "o" in v:
        return _Object(v["o"])
    if "d" in v:
        whole = math.trunc(v["d"])
        return _ZERO + datetime.timedelta(days=whole, milliseconds=round(abs(v["d"] - whole) * 86400000))
    if "f" in v:
        return float(v["f"])
    if "l" in v:
        return [_read(x) for x in v["l"]]
    return _own.get(v["p"])


def _called(f):
    """The functions of the scripts in progress, the last one first: their unit, their name and their line."""
    stack = []
    while f:
        # Before Python 3.12, these were functions of their own.
        if f.f_code.co_filename in _units and f.f_code.co_name not in ("<listcomp>", "<dictcomp>", "<setcomp>"):
            stack.append([f.f_code.co_filename, f.f_code.co_name, f.f_lineno])
        f = f.f_back
    return stack


def _ask(what, **more):
    global _stopped
    if _stopped:
        raise _Stop()
    # What is written in the log says who has written it.
    if what in ("get", "set"):
        more["from"] = _called(sys._getframe(1))
    _send({"ask": what, **more})
    answer = _listen()
    if answer.get("stop"):
        _stopped = True
        raise _Stop()
    if "error" in answer:
        raise COMException(answer["error"])
    return _read(answer.get("value"))


def _listen():
    """Until the answer comes: meanwhile the runner may need something of this side."""
    while True:
        line = _in.readline()
        if not line:
            os._exit(0)
        message = json.loads(line)
        if "do" not in message:
            return message
        _do(message)


class _Object:
    """One of the runner."""

    __slots__ = ("_number",)

    def __init__(self, number):
        _put(self, "_number", number)

    def __del__(self):
        _gone.append(self._number)

    def __getattr__(self, name):
        if name.startswith("__") and name.endswith("__"):
            raise AttributeError(name)
        return _Member(self, name)

    def __setattr__(self, name, value):
        _ask("set", object=self._number, name=name, args=[], value=_give(value))

    def __getitem__(self, at):
        return _ask("get", object=self._number, name="Item", args=_places(at))

    def __setitem__(self, at, value):
        _ask("set", object=self._number, name="Item", args=_places(at), value=_give(value))

    def __iter__(self):
        raise TypeError("the object cannot be gone through: it is not a list")

    def __eq__(self, other):
        return isinstance(other, (_Object, _Member)) and _ask("same", args=[_give(self), _give(other)])

    def __hash__(self):
        return 1

    def __bool__(self):
        # Of any object, whether it is there or not: what has to be asked is `Exists`.
        raise RuntimeError("Unable to convert the specified object to the bool object.")

    def __str__(self):
        return _ask("text", object=self._number)

    # What the objects of TestComplete have in Python for a name that is only known while it runs.
    def __getprop__(self, name, *at):
        return _ask("get", object=self._number, name=name, args=[_give(a) for a in at])

    def __setprop__(self, name, *at):
        if not at:
            raise TypeError("__setprop__ needs the value")
        _ask("set", object=self._number, name=name, args=[_give(a) for a in at[:-1]], value=_give(at[-1]))

    def __callmethod__(self, name, *args):
        return _ask("get", object=self._number, name=name, args=[_give(a) for a in args])


def _places(at):
    return [_give(x) for x in at] if isinstance(at, tuple) else [_give(at)]


class _Member:
    """`object.name`, until it is known whether it is called, looked at with something between brackets, or only read. The runner does not tell a property from
    a method: reading the second one would do it."""

    __slots__ = ("_of", "_name")

    def __init__(self, of, name):
        _put(self, "_of", of)
        _put(self, "_name", name)

    def __call__(self, *args):
        return _ask("get", object=self._of._number, name=self._name, args=[_give(a) for a in args])

    def __getitem__(self, at):
        if isinstance(at, slice):
            return _value(self)[at]
        return _ask("get", object=self._of._number, name=self._name, args=_places(at))

    def __setitem__(self, at, value):
        _ask("set", object=self._of._number, name=self._name, args=_places(at), value=_give(value))

    def __getattr__(self, name):
        v = _value(self)
        if v is self:
            raise AttributeError(f"'{self._name}' is a method, and has no '{name}'")
        return getattr(v, name)

    def __setattr__(self, name, value):
        setattr(_value(self), name, value)

    def __hash__(self):
        return hash(_value(self))


def _through(name):
    # In the code of the units they are read where they are written; these are for the rest, as `eval`.
    def one(self, *args):
        v = _value(self)
        if type(v) is _Member:
            # A method by itself.
            return {"__bool__": True, "__eq__": self is args[:1], "__ne__": self is not args[:1]}.get(name, f"<method {self._name}>")
        return _PLAIN[name](v, *map(_value, args))
    return one


_PLAIN = {"__str__": str, "__bool__": bool, "__int__": int, "__float__": float, "__len__": len, "__iter__": iter, "__repr__": repr}
for _n in ("add", "sub", "mul", "truediv", "floordiv", "mod", "eq", "ne", "lt", "le", "gt", "ge", "contains"):
    _PLAIN[f"__{_n}__"] = getattr(__import__("operator"), _n)
for _n in _PLAIN:
    setattr(_Member, _n, _through(_n))


def _value(v):
    """What is behind a member that is only read."""
    if type(v) is not _Member:
        return v
    # A method that is kept in a variable is not done.
    if _known(v._of, v._name):
        return v
    return _ask("get", object=v._of._number, name=v._name, args=[])


def _known(of, name):
    key = (of._number, name)
    if key not in _names:
        _names[key] = _ask("method", object=of._number, name=name)
    return _names[key]


class _Reads(ast.NodeTransformer):
    """Puts `$value` around each `a.b` that is neither called nor followed by brackets."""

    def visit_Call(self, node):
        node.func = self.inside(node.func)
        node.args = [self.visit(a) for a in node.args]
        node.keywords = [self.visit(k) for k in node.keywords]
        return node

    def visit_Subscript(self, node):
        node.value = self.inside(node.value)
        node.slice = self.visit(node.slice)
        return node

    def inside(self, node):
        if isinstance(node, ast.Attribute):
            node.value = self.visit(node.value)
            return node
        return self.visit(node)

    def visit_Attribute(self, node):
        node.value = self.visit(node.value)
        if not isinstance(node.ctx, ast.Load):
            return node
        return ast.copy_location(ast.Call(ast.copy_location(ast.Name("$value", ast.Load()), node), [node], []), node)

    # The names of what a `case` compares with are not calculated.
    def visit_match_case(self, node):
        node.guard = node.guard and self.visit(node.guard)
        node.body = [self.visit(x) for x in node.body]
        return node

    def visit_AnnAssign(self, node):
        node.value = node.value and self.visit(node.value)
        return node


def _code(text, name, mode="exec"):
    return compile(_Reads().visit(ast.parse(text, name, mode)), name, mode)


class _Finder(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    """The units of the project are modules."""

    def find_spec(self, name, path=None, target=None):
        return importlib.util.spec_from_loader(name, self) if name in _units else None

    def create_module(self, spec):
        return None

    def exec_module(self, module):
        exec(_code(_units[module.__name__], module.__name__), module.__dict__)


class _All(dict):
    """The names that the code of a step sees: its own, and the units by theirs."""

    def __missing__(self, name):
        if name in _units:
            return importlib.import_module(name)
        raise KeyError(name)


_steps = _All()


def _said(v):
    try:
        return str(v)
    except Exception:
        return _repr(type(v))


def _failed(e):
    if isinstance(e, _Stop):
        return {"stop": True}
    text = _said(e)
    out = {"failed": text if isinstance(e, COMException) else f"{type(e).__name__}: {text}"}
    if isinstance(e, SyntaxError) and e.filename in _units:
        return {"failed": f"SyntaxError: {e.msg}", "unit": e.filename, "line": e.lineno or 0}
    at = e.__traceback__
    while at:
        if at.tb_frame.f_code.co_filename in _units:
            out["unit"], out["line"] = at.tb_frame.f_code.co_filename, at.tb_lineno
        at = at.tb_next
    return out


# The functions that answer the steps of the scenarios: `@given("the form is open")`, `@beforescenario`.
_answers = []


def _step(kind):
    def one(text):
        def keep(f):
            _answers.append((kind, text, f))
            return f
        return keep
    return one


def _hook(kind):
    def keep(f):
        _answers.append((kind, "", f))
        return f
    return keep


for _n in ("given", "when", "then", "step"):
    setattr(builtins, _n, _step(_n))
for _n in ("beforefeature", "afterfeature", "beforescenario", "afterscenario"):
    setattr(builtins, _n, _hook(_n))


def _run(m):
    what = m["do"]
    if what == "begin":
        _units.update(m["units"])
        sys.path += m["path"]
        for name, v in m["names"].items():
            setattr(builtins, name, _read(v))
        for name in m["functions"]:
            setattr(builtins, name, lambda *a, _n=name: _ask("function", name=_n, args=[_give(x) for x in a]))
        if m["marks"]:
            _marks(True)
    elif what == "call":
        v = getattr(importlib.import_module(m["unit"]), m["name"])(*[_read(a) for a in m["args"]])
        return asyncio.run(v) if inspect.iscoroutine(v) else v
    elif what == "answers":
        importlib.import_module(m["unit"])
        return [[kind, text] for kind, text, _ in _answers]
    elif what == "answer":
        # A process that has been cut begins again without them: in the same order, they have the same places.
        for unit in m["units"]:
            importlib.import_module(unit)
        v = _answers[m["number"]][2](*[_read(a) for a in m["args"]])
        return asyncio.run(v) if inspect.iscoroutine(v) else v
    elif what == "variable":
        unit = importlib.import_module(m["unit"])
        if "value" in m:
            return setattr(unit, m["name"], _read(m["value"]))
        return getattr(unit, m["name"])
    elif what == "eval":
        try:
            code = _code(m["text"].strip(), "<step>", "eval")
        except SyntaxError:
            if not m["whole"]:
                raise
            return exec(_code(m["text"], "<step>"), {"__builtins__": builtins}, _steps)
        return eval(code, {"__builtins__": builtins}, _steps)
    elif what == "syntax":
        try:
            compile(m["text"], "<unit>", "exec", ast.PyCF_ONLY_AST)
        except (SyntaxError, ValueError) as e:
            return [getattr(e, "lineno", 0) or 0, getattr(e, "msg", None) or str(e)]
    elif what == "here":
        return _here(m)


def _do(m):
    global _stopped, _depth
    _depth += 1
    try:
        answer = {"value": _give(_run(m))}
    except BaseException as e:
        answer = _failed(e)
    _depth -= 1
    if _depth == 0:
        _stopped = False
    _send({"done": True, **answer})


# Pauses. Only with `--debug`: it is slower.
_frame = None


def _marks(yes):
    sys.settrace(_enters if yes else None)


def _enters(frame, event, arg):
    return _line if frame.f_code.co_filename in _units else None


def _line(frame, event, arg):
    global _frame
    if event != "line":
        return _line
    unit, line = frame.f_code.co_filename, frame.f_lineno
    if _ask("stops", unit=unit, line=line):
        stack = _called(frame)
        before, _frame = _frame, frame
        try:
            _ask("at", unit=unit, line=line, stack=stack[::-1])
        finally:
            _frame = before
    return _line


def _here(m):
    names, inside = _frame.f_locals, _frame.f_globals
    if m["what"] == "names":
        return [n for n, v in names.items() if not n.startswith("__") and not inspect.ismodule(v) and not (names is inside and callable(v))]
    if m["what"] == "whole":
        v = names[m["name"]]
        return _repr(v) if not isinstance(v, (_Object, _Member)) else _said(v)
    if m["what"] == "set":
        _write(m["name"], _read(m["value"]))
        return None
    try:
        return eval(_code(m["text"].strip(), "<here>", "eval"), inside, names)
    except SyntaxError:
        own = dict(names)
        exec(_code(m["text"], "<here>"), inside, own)
        for n, v in own.items():
            if n not in names or names[n] is not v:
                _write(n, v)


def _write(name, value):
    _frame.f_locals[name] = value
    if sys.version_info < (3, 13) and _frame.f_locals is not _frame.f_globals:
        # Before, it was only a copy.
        import ctypes
        names = _frame.f_locals
        names[name] = value
        ctypes.pythonapi.PyFrame_LocalsToFast(ctypes.py_object(_frame), ctypes.c_int(0))


setattr(builtins, "$value", _value)
builtins.COMException = COMException
sys.meta_path.insert(0, _Finder())
_send({"ready": list(sys.version_info[:3])})
while True:
    _listen()
