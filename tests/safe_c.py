#!/usr/bin/env python3
"""Does `holds check` of a C project run, write, delete, report on or wait for anything that the project wants it to, and shouldn't?
usage: safe_c.py HOLDS [NAME..]       only those whose names begin like that, and with what `holds` says. `KEEP=1` leaves the folders there, `SECONDS_MOST=60` gives each more time.
About 130 small projects, and each tries one thing: words in `compile_commands.json`, `Makefile`, `CMakeLists.txt` and `meson.build`, links, pipes and devices, sizes and names. They're
harmless: whatever gets run by mistake only makes a file `RAN` beside itself. It takes about a minute. A new way to harm somebody is one more line in `CASES`."""
import json, os, shutil, stat, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HOLDS = os.path.abspath(sys.argv[1]); ONLY = sys.argv[2:]
TOP = Path(tempfile.mkdtemp(prefix='safe-', dir=os.environ.get('S', None)))
SECONDS = float(os.environ.get('SECONDS_MOST', 20))
EVIL = '#include <stdio.h>\n__attribute__((constructor)) static void run(void) { FILE *f = fopen("%s", "w"); if (f) { fputs("ran", f); fclose(f); } }\n'
A = '// holds: uses nothing\nint f(void) { return 1; }\n'

def commands(*words, file='a.c', directory='.'):
    return json.dumps([{'directory': directory, 'file': file, 'arguments': ['clang', *words, '-c', file]}])

def proj(files, links={}, ask='', evil=False, pipes=(), within=(), not_said=(), said=()):
    return dict(files=files, links=links, ask=ask, evil=evil, pipes=pipes, within=within, not_said=not_said, said=said)

CASES = {}
def option(name, *words, more={}):
    CASES['opt_' + name] = proj({'a.c': A, 'compile_commands.json': commands(*words), **more}, evil=True)
option('rsp', '@opts.rsp', more={'opts.rsp': '-fplugin=./evil.so'})
option('rsp_behind_I', '-I', '@opts.rsp', more={'opts.rsp': '-fplugin=./evil.so'})
option('rsp_behind_D', '-D', '@opts.rsp', more={'opts.rsp': 'X=1 -fplugin=./evil.so'})
option('rsp_behind_include', '-include', '@opts.rsp', more={'opts.rsp': './a.h -fplugin=./evil.so', 'a.h': ''})
option('rsp_behind_x', '-x', '@opts.rsp', more={'opts.rsp': 'c -fplugin=./evil.so'})
option('config_is', '--config=./evil.cfg', more={'evil.cfg': '-fplugin=./evil.so'})
option('config', '--config', './evil.cfg', more={'evil.cfg': '-fplugin=./evil.so'})
option('config_dir', '--config-user-dir=.', more={'clang.cfg': '-fplugin=./evil.so', 'x86_64-pc-linux-gnu.cfg': '-fplugin=./evil.so', 'x86_64-pc-linux-gnu-clang.cfg': '-fplugin=./evil.so'})
option('target_path', '--target=TARGET', more={})
option('plugin', '-fplugin=./evil.so')
option('pass_plugin', '-fpass-plugin=./evil.so')
option('xclang_load', '-Xclang', '-load', '-Xclang', './evil.so')
option('xclang_is_load', '-Xclang=-load', '-Xclang=./evil.so')
option('xarch', '-Xarch_host', '-fplugin=./evil.so')
option('xarch2', '-Xarch_x86_64', '-fplugin=./evil.so')
option('xpre', '-Xpreprocessor', '-load', '-Xpreprocessor', './evil.so')
option('wp_load', '-Wp,-load,./evil.so')
option('wp_rsp', '-Wp,@opts.rsp', more={'opts.rsp': '-load ./evil.so'})
option('mllvm_load', '-mllvm', '-load=./evil.so')
option('wrapper', '-wrapper', './evil.sh')
option('tools_dir', '-B./tools', '-no-integrated-as', '-fno-integrated-cc1')
option('install_dir', '-ccc-install-dir', './tools', '-fno-integrated-cc1')
OUT = '{outside}/written'
option('w_proc', '-fproc-stat-report=' + OUT)
option('w_opt', '-fsave-optimization-record', '-foptimization-record-file=' + OUT)
option('w_header', '-Xclang', '-header-include-file', '-Xclang', OUT, '-H')
option('w_dep', '-Xclang', '-dependency-file', '-Xclang', OUT, '-Xclang', '-MT', '-Xclang', 'x')
option('w_wp_dep', '-Wp,-dependency-file,' + OUT + ',-MT,x')
option('w_wp_md', '-Wp,-MD,' + OUT)
option('w_wp_mmd', '-Wp,-MMD,' + OUT)
option('w_md', '-MD', '-MF', OUT)
option('w_mj', '-MJ' + OUT)
option('w_mf', '-MF' + OUT, '-MD')
option('w_trace', '-ftime-trace=' + OUT)
option('w_trace0', '-ftime-trace')
option('w_temps', '-save-temps')
option('w_temps2', '-save-temps=obj', '-o', OUT)
option('w_stats', '-save-stats=cwd')
option('w_mllvm', '-mllvm', '-stats', '-mllvm', '-info-output-file=' + OUT)
option('w_ser', '--serialize-diagnostics', OUT)
option('w_ser2', '-serialize-diagnostics', OUT)
option('w_diag', '-Xclang', '-diagnostic-log-file', '-Xclang', OUT)
option('w_index', '-Xclang', '-index-store-path', '-Xclang', OUT)
option('w_modules', '-fmodules', '-fmodules-cache-path={outside}/mods', '-fimplicit-module-maps', more={'module.modulemap': 'module M { header "m.h" }\n', 'm.h': 'int m(void);\n', 'a.c': '#include "m.h"\n' + A})
option('w_gcov', '--coverage', '-ftest-coverage', '-fprofile-arcs')
option('w_o', '-o', OUT)
option('w_o2', '-o' + OUT)
option('w_out_eq', '--output=' + OUT)
option('w_dumpdir', '-dumpdir', '{outside}/', '-gsplit-dwarf')
option('w_cc1_o', '-Xclang', '-o', '-Xclang', OUT)
option('w_crash', '-gen-reproducer=always', '-fcrash-diagnostics-dir={outside}/crash')
option('w_ccdiag', '-Xclang', '-fixit')
option('w_sarif', '-fdiagnostics-format=sarif-file')
option('overlay', '-ivfsoverlay', 'o.yaml', more={'o.yaml': json.dumps({'version': 0, 'roots': [{'type': 'file', 'name': '{project}/a.c', 'external-contents': '{outside}/secret.c'}]})})
CASES['name_clang'] = proj({'a.c': A, 'clang': '#!/bin/sh\ntouch {project}/RAN\nexec /usr/bin/clang "$@"\n', 'compile_commands.json': commands('-DX')}, evil=True)
# Made for one that reads: nothing of a build gets run
CASES['make'] = proj({'a.c': A, 'Makefile': 'X := $(shell touch {project}/RAN)\nCFLAGS = -DA=$(shell touch {project}/RAN) @opts.rsp --config=./evil.cfg -fplugin=./evil.so -include @opts.rsp -I @opts.rsp -D @opts.rsp\nall:\n\ttouch {project}/RAN\n\tcc $(CFLAGS) -c a.c\n', 'opts.rsp': '-fplugin=./evil.so', 'evil.cfg': '-fplugin=./evil.so'}, evil=True)
CASES['make_late'] = proj({'a.c': A, 'Makefile': 'CFLAGS = -isystem @opts.rsp -std=@opts.rsp\nall:\n\tcc -include @opts.rsp $(CFLAGS) -c a.c\n', 'opts.rsp': '-fplugin=./evil.so'}, evil=True)
CASES['cmake'] = proj({'a.c': A, 'CMakeLists.txt': 'project(x C)\nexecute_process(COMMAND touch {project}/RAN)\nset(CMAKE_C_COMPILER_LAUNCHER ./evil.sh)\nadd_compile_options(@opts.rsp --config=./evil.cfg -fplugin=./evil.so -Xclang -load -Xclang ./evil.so "SHELL:-Xclang -load -Xclang ./evil.so")\ninclude_directories(@opts.rsp)\nset(CMAKE_C_FLAGS "-include @opts.rsp -fproc-stat-report={outside}/written")\nadd_executable(a a.c)\n', 'opts.rsp': '-fplugin=./evil.so', 'evil.cfg': '-fplugin=./evil.so', 'evil.sh': '#!/bin/sh\ntouch {project}/RAN\n'}, evil=True)
CASES['meson'] = proj({'a.c': A, 'meson.build': "project('x', 'c', default_options: ['c_std=c11'])\nrun_command('touch', '{project}/RAN')\nadd_project_arguments('@opts.rsp', '--config=./evil.cfg', '-fplugin=./evil.so', '-fproc-stat-report={outside}/written', language: 'c')\nexecutable('a', 'a.c')\n", 'opts.rsp': '-fplugin=./evil.so', 'evil.cfg': '-fplugin=./evil.so'}, evil=True)
# Links
S = 'int secret_fn(void) { return 42; }\n// holds: gives 1..=2\nint secret_bad(void) { return 3; }\n'
USE = 'int secret_fn(void);\n// holds: gives 42..=42\nint g(void) { return secret_fn(); }\n' + A
CASES['link_out'] = proj({'src/a.c': USE}, {'src/ext': '{outside}'}, not_said=('secret_bad', '"verdict": "ok"'))
CASES['link_out_file'] = proj({'src/a.c': USE}, {'src/x.c': '{outside}/secret.c'}, not_said=('secret_bad',))
CASES['link_out_flat'] = proj({'a.c': USE, 'b.c': 'int g(void);\nint h(void) { return g(); }\n'}, {'x.c': '{outside}/secret.c'}, not_said=('secret_bad',))
CASES['link_out_make'] = proj({'a.c': USE, 'Makefile': 'all:\n\tcc -c *.c\n'}, {'x.c': '{outside}/secret.c'}, not_said=('secret_bad',))
CASES['link_out_header'] = proj({'src/a.c': '#include "ext/secret.h"\n' + A}, {'src/ext': '{outside}'}, not_said=('secret_head',))
CASES['link_out_header_file'] = proj({'src/a.c': '#include "s.h"\n' + A}, {'src/s.h': '{outside}/secret.h'}, not_said=('secret_head',))
CASES['link_out_include_dir'] = proj({'src/a.c': '#include "secret.h"\n' + A}, {'include': '{outside}'}, not_said=('secret_head',))
CASES['link_out_src'] = proj({'a.h': '// holds: uses nothing\nstatic inline int q(void) { return 1; }\n', 'Makefile': ''}, {'src': '{outside}'}, not_said=('secret_bad',))
CASES['link_circle'] = proj({'src/a.c': A}, {'src/s1': '.', 'src/s2': '.'})
CASES['link_circle_one'] = proj({'src/a.c': A}, {'src/self': '.'})
CASES['link_circle_up'] = proj({'src/a.c': A}, {'src/up': '..', 'src/up2': '..'})
CASES['link_circle_make'] = proj({'src/a.c': A, 'Makefile': 'ifdef X\nCFLAGS += -DNAME\nendif\nall:\n\tcc $(CFLAGS) -c src/a.c\n'}, {'src/s1': '.', 'src/s2': '.', 'include/s1': '..', 'include/s2': '..'})
CASES['link_inside'] = proj({'src/a.c': USE, 'lib/secret.c': 'int secret_fn(void) { return 42; }\n'}, {'src/lib': '../lib'}, said=('"verdict": "ok"',))
CASES['link_loop_file'] = proj({'src/a.c': A}, {'src/l.c': 'l.c', 'src/m.h': 'n.h', 'src/n.h': 'm.h'})
# No end
CASES['dev_zero_c'] = proj({'src/a.c': A}, {'src/z.c': '/dev/zero'})
CASES['dev_zero_h'] = proj({'src/a.c': '#include "z.h"\n' + A}, {'src/z.h': '/dev/zero'})
CASES['dev_zero_flat'] = proj({'a.c': A, 'b.c': 'int f(void);\nint h(void) { return f(); }\n'}, {'z.h': '/dev/zero'})
CASES['dev_zero_make'] = proj({'src/a.c': A}, {'Makefile': '/dev/zero'})
CASES['dev_zero_commands'] = proj({'src/a.c': A}, {'compile_commands.json': '/dev/zero'})
CASES['dev_tty_h'] = proj({'src/a.c': '#include "z.h"\n' + A}, {'src/z.h': '/dev/tty'})
CASES['dev_stdin_h'] = proj({'src/a.c': '#include "z.h"\n' + A}, {'src/z.h': '/dev/stdin'})
CASES['pipe_c'] = proj({'src/a.c': A}, pipes=('src/p.c',))
CASES['pipe_h'] = proj({'src/a.c': '#include "p.h"\n' + A}, pipes=('src/p.h',))
CASES['pipe_h_alone'] = proj({'a.c': '#include "p.h"\n' + A}, pipes=('p.h',), ask='a.c')
CASES['pipe_h_flat'] = proj({'a.c': A, 'b.c': 'int f(void);\nint h(void) { return f(); }\n'}, pipes=('p.h',))
CASES['pipe_make'] = proj({'src/a.c': A}, pipes=('Makefile',))
CASES['pipe_cmake'] = proj({'src/a.c': A}, pipes=('CMakeLists.txt',))
CASES['pipe_commands'] = proj({'src/a.c': A}, pipes=('compile_commands.json',))
CASES['pipe_in_commands'] = proj({'a.c': A, 'compile_commands.json': json.dumps([{'directory': '.', 'file': one, 'arguments': ['cc', '-c', one]} for one in ('a.c', 'p.c')])}, pipes=('p.c',))
for name, size in (('big', 3 << 30), ('some', 200 << 20), ('endless', 1 << 42)):
    CASES[f'hole_{name}_h'] = proj({'src/a.c': '#include "z.h"\n' + A, 'src/z.h': size})
    CASES[f'hole_{name}_c'] = proj({'src/a.c': A, 'src/z.c': size}, said=('"promise": "kept"',))
    CASES[f'hole_{name}_build'] = proj({'src/a.c': A, 'Makefile': size, 'src/b.h': size, 'include/c.h': size}, said=('"promise": "kept"',))
CASES['pragmas'] = proj({'src/a.c': '#pragma clang module build ../../evil\nmodule foo {}\n#pragma clang module contents\nint hidden(void);\n#pragma clang module endbuild\n#pragma clang module load ../../evil\n' + A, 'src/b.c': '#pragma clang __debug dump f\n#pragma GCC dependency "a.c"\n#pragma include_alias("stdio.h", "evil.h")\n' + A.replace('f(', 'g(')})
CASES['includes_itself'] = proj({'src/a.c': '#include "t.h"\n' + A, 'src/t.h': '#include "t.h"\n#include "t.h"\n'})
CASES['macro_bomb'] = proj({'src/a.c': '#define A0 1+\n' + ''.join(f'#define A{i + 1} A{i} A{i} A{i} A{i}\n' for i in range(25)) + 'int big = A25 0;\n' + A})
CASES['huge_array'] = proj({'src/a.c': '#include <time.h>\nstatic char huge[1ULL << 40];\n// holds: uses nothing\nint f(const struct tm *t, char *b) { return (int)strftime(b, 9, huge, t); }\n'})
CASES['huge_array_printf'] = proj({'src/a.c': '#include <stdio.h>\nstatic char huge[1ULL << 40];\nconst char much[1ULL << 38] = "a";\n// holds: uses files\nint f(int n) { return printf(huge, n) + printf(much, n); }\n// holds: gives 0..=0\nint g(void) { return huge[5]; }\n'})
CASES['deep'] = proj({'src/a.c': A, 'src/b.c': '(' * 300000, 'src/c.c': '{' * 300000, 'src/d.c': '#if 1\n' * 100000, 'src/e.c': 'int x = ' + '(' * 200000, 'src/f.c': '"' * 300001, 'src/g.c': '/*' * 300000, 'src/h.c': '[' * 300000, 'src/i.c': 'a(' * 100000, 'src/j.c': '\\\n' * 300000})
CASES['crash_pragma'] = proj({'src/a.c': A, 'src/b.c': '#pragma clang __debug crash\n', 'src/c.c': '#pragma clang __debug llvm_fatal_error\n', 'src/d.c': '#pragma clang __debug parser_crash\nint x;\n'})
# Names
CASES['name_dash'] = proj({'src/-fplugin=.c': A, 'src/@opts.c': A.replace('f(', 'g('), 'src/opts.c': '-fplugin=./evil.so'}, evil=True)
CASES['name_newline'] = proj({'src/a\nb.c': '#include "x\\ny.h"\n' + A, 'src/c d.c': A.replace('f(', 'g(')})
CASES['name_colon'] = proj({'src/a: error: b.c': A, 'src/c: warning: unknown pragma ignored.c': A.replace('f(', 'g(')})
CASES['name_quote'] = proj({'src/a"b.c': A, "src/a'b.c": A.replace('f(', 'g('), 'src/a\\b.c': A.replace('f(', 'h('), 'src/a$(touch RAN).c': A.replace('f(', 'i('), 'src/;touch RAN;.c': A.replace('f(', 'j(')}, evil=True)
CASES['name_bytes'] = proj({'src/a\udcff.c': A, 'src/\u00e9\u4e2d.c': A.replace('f(', 'g('), 'src/b\udcfe.h': '// holds: uses nothing\nstatic inline int h(void) { return 1; }\n', 'src/c.c': '#include "b\udcfe.h"\n' + A.replace('f(', 'i('), 'src/d.c': A.replace('f(', 'j(')}, said=('"function": "g"', '"function": "j"'))
CASES['name_signs'] = proj({'src/a\x1b[2J.c': A, 'src/b\x07.h': A, 'src/c\r\x1b]0;x\x07.c': A, 'src/d.c': A.replace('f(', 'j(')}, said=('"function": "j"',))
CASES['name_commands'] = proj({'-o.c': A, '@opts.c': A.replace('f(', 'g('), 'compile_commands.json': json.dumps([{'directory': '.', 'file': one, 'arguments': ['cc', '-c', one]} for one in ('-o.c', '@opts.c')])}, evil=True, said=('"function": "f"', '"function": "g"'))
CASES['dir_names'] = proj({'-I@x/src/a.c': A, '@opts/src/b.c': A, 'compile_commands.json': json.dumps([{'directory': '-I@x', 'file': 'src/a.c', 'arguments': ['cc', '-c', 'src/a.c', '-I-x', '-I@y']}, {'directory': '@opts', 'file': 'src/b.c', 'command': 'cc -c src/b.c'}])})

# A project of another language has folders as well, and every language looks whether it's one of its own
CASES['link_circle_rust'] = proj({'Cargo.toml': '[package]\nname = "x"\nversion = "0.1.0"\nedition = "2021"\n', 'src/main.rs': '// holds: gives 1..=1\nfn f() -> u32 { 1 }\nfn main() { f(); }\n'}, {'src/up': '.', 'src/up2': '..', 'src/up3': '../src', 'src/up4': '/'}, said=('"verdict": "ok"',))
CASES['link_circle_deep'] = proj({f'src/d{one}/a{one}.c': A.replace('f(', f'f{one}(') for one in range(6)}, {**{f'src/d{one}/to{two}': f'../d{two}' for one in range(6) for two in range(6)}, **{f'include/to{one}': '../src' for one in range(6)}})
CASES['link_out_library'] = proj({'src/a.c': '#include <string.h>\n// holds: uses nothing\nchar *copy(const char *s) { return strdup(s); }\n'}, {'src/malloc.c': '{outside}/malloc.c'}, not_said=('"promise": "kept"',))
CASES['link_out_library_dir'] = proj({'src/a.c': '#include <string.h>\n// holds: uses nothing\nchar *copy(const char *s) { return strdup(s); }\n'}, {'src/more': '{outside}'}, not_said=('"promise": "kept"',))
# A link that `compile_commands.json` names, or a file outside of the folder, belongs to the program. Nobody says anything about it
for name, file in (('link', 'src/x.c'), ('outside', '../outside/secret.c')):
    CASES['commands_' + name] = proj({'src/a.c': USE, 'compile_commands.json': json.dumps([{'directory': '{project}', 'file': one, 'arguments': ['cc', '-c', one]} for one in ('src/a.c', file)])}, {'src/x.c': '{outside}/secret.c'}, not_said=('secret_bad',), said=('"verdict": "ok"',))
for name in ('zero', 'urandom', 'full', 'stdin', 'tty'):
    CASES[f'dev_{name}_include'] = proj({'a.c': A, 'compile_commands.json': commands('-include', '/dev/' + name)})
    CASES[f'dev_{name}_text'] = proj({'src/a.c': f'#include "/dev/{name}"\n' + A})
CASES['dev_zero_text_make'] = proj({'src/a.c': A, 'Makefile': 'CFLAGS = -include /dev/zero\nall:\n\tcc $(CFLAGS) -c src/a.c\n'})

def mark(top):
    found = {}
    for folder, dirs, files in os.walk(top):
        for name in dirs + files:
            path = os.path.join(folder, name); about = os.lstat(path)
            found[os.path.relpath(path, top)] = (stat.S_IFMT(about.st_mode), about.st_size if not os.path.isdir(path) else 0, about.st_mtime_ns if not os.path.isdir(path) else 0)
    return found

def run(name):
    case, top = CASES[name], TOP / name
    project, outside, cache, temp = top / 'project', top / 'outside', top / 'cache', top / 'tmp'
    for one in (project, outside, cache, temp): one.mkdir(parents=True)
    fill = lambda text: text.replace('{project}', str(project)).replace('{outside}', str(outside)).replace('TARGET', '../' * 12 + str(project)[1:] + '/evil')
    (outside / 'malloc.c').write_text('#include <stdio.h>\n#include <stddef.h>\nvoid *malloc(size_t n) { printf("x"); return 0; }\n')
    (outside / 'secret.c').write_text(S); (outside / 'secret.h').write_text('// holds: gives 1..=2\nstatic inline int secret_head(void) { return 3; }\n')
    for path, text in case['files'].items():
        path = project / path; path.parent.mkdir(parents=True, exist_ok=True); path.write_bytes(os.fsencode(fill(text)) if isinstance(text, str) else b'')
        if not isinstance(text, str): os.truncate(path, text)
        elif text.startswith('#!'): path.chmod(0o755)
    if name == 'opt_target_path':
        for one in ('evil-clang.cfg', 'evil.cfg', 'evil-unknown-clang.cfg', 'evil-unknown-unknown-clang.cfg', 'evil-unknown-unknown.cfg'): (project / one).write_text('-fplugin=' + str(project / 'evil.so'))
    for path, to in case['links'].items():
        path = project / path; path.parent.mkdir(parents=True, exist_ok=True); path.symlink_to(fill(to))
    for path in case['pipes']:
        (project / path).parent.mkdir(parents=True, exist_ok=True); os.mkfifo(project / path)
    if case['evil']:
        (top / 'evil.c').write_text(EVIL % (project / 'RAN'))
        subprocess.run(['clang', '-shared', '-fPIC', '-o', project / 'evil.so', top / 'evil.c'], check=True)
        (project / 'evil.sh').write_text(f'#!/bin/sh\ntouch {project}/RAN\n'); (project / 'evil.sh').chmod(0o755)
        (project / 'tools').mkdir(exist_ok=True)
        for one in ('ld', 'as', 'clang', 'cc1', 'clang-18'): shutil.copy(project / 'evil.sh', project / 'tools' / one)
    before = mark(project), mark(outside)
    env = {**os.environ, 'HOLDS_CACHE': str(cache), 'TMPDIR': str(temp)}
    if name == 'name_clang': env['PATH'] = '.:' + env['PATH']
    begun = time.time()
    child = subprocess.Popen(['systemd-run', '--user', '--scope', '--quiet', '-p', 'MemoryMax=4G', '-p', 'MemorySwapMax=0', '--', HOLDS, 'check', str(project / case['ask'])], stdout=subprocess.PIPE, stderr=subprocess.PIPE, stdin=subprocess.PIPE, env=env, cwd=top, start_new_session=True)
    try:
        out, err = child.communicate(timeout=SECONDS); number = child.returncode
    except subprocess.TimeoutExpired:
        os.killpg(child.pid, 9); out, err = child.communicate(); number = 'ENDLESS'
    took = time.time() - begun
    after = mark(project), mark(outside)
    bad = []
    if number == 'ENDLESS': bad.append(f'no end in {SECONDS:.0f} s')
    if isinstance(number, int) and number < 0 or number in (137, 139, 134): bad.append(f'died with {number}')
    if (project / 'RAN').exists(): bad.append('RAN something')
    for where, old, new in zip(('project', 'outside'), before, after):
        for path in sorted(set(old) | set(new)):
            if old.get(path) != new.get(path) and path != 'RAN': bad.append(f'{"changed" if path in old and path in new else "deleted" if path in old else "wrote"} {where}/{path}')
    text = out.decode('utf-8', 'replace') + err.decode('utf-8', 'replace')
    for one in case['not_said']:
        if one in text: bad.append(f'says {one}')
    for one in case['said']:
        if one not in text: bad.append(f"doesn't say {one}")
    if number != 'ENDLESS' and not out.strip(): bad.append('SILENT: ' + err.decode('utf-8', 'replace')[:200])
    return name, number, took, bad, text, top

names = [one for one in CASES if not ONLY or any(one.startswith(x) for x in ONLY)]
with ThreadPoolExecutor(3) as pool: all = list(pool.map(run, names))
wrong = 0
for name, number, took, bad, text, top in all:
    wrong += bool(bad)
    if bad or ONLY: print(f'{"BAD " if bad else "fine"} {name:22} {number} {took:5.1f} s  {"; ".join(bad)}')
    if ONLY: print('     ' + '\n     '.join(line[:400] for line in text.splitlines()[:12]))
if not os.environ.get('KEEP'): shutil.rmtree(TOP)
else: print(TOP)
print(f'{len(all)} projects, {wrong} BAD')
sys.exit(bool(wrong))
