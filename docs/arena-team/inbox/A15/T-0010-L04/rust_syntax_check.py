import sys
import tree_sitter_rust as tsr
from tree_sitter import Language, Parser
lang = Language(tsr.language())
p = Parser(lang)
bad = 0
for path in sys.argv[1:]:
    src = open(path, 'rb').read()
    t = p.parse(src)
    errs = []
    def walk(n):
        if n.type == 'ERROR' or n.is_missing:
            errs.append((n.start_point, n.type, n.is_missing))
        for c in n.children:
            walk(c)
    walk(t.root_node)
    print(path, 'bytes', len(src), 'syntax_errors', len(errs), errs[:5])
    bad += len(errs)
sys.exit(1 if bad else 0)
