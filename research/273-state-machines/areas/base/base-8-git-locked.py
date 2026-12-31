import os,signal,subprocess,time,sys,shutil
env=dict(os.environ,GIT_CONFIG_GLOBAL='/dev/null',GIT_AUTHOR_NAME='T',GIT_AUTHOR_EMAIL='t@localhost',GIT_COMMITTER_NAME='T',GIT_COMMITTER_EMAIL='t@localhost')
import tempfile
T=tempfile.mkdtemp(); os.chdir(T)
def r(*a,cwd='.',c=True):
    p=subprocess.run(a,cwd=cwd,env=env,capture_output=True,text=True)
    if c and p.returncode: print(a,p.stderr)
    return p
r('git','init','-q','-b','main','src'); os.mkdir('src/big')
for i in range(5000): open(f'src/big/{i}','wb').write(os.urandom(2000))
r('git','add','.',cwd='src'); r('git','commit','-qm','a',cwd='src'); A=r('git','rev-parse','HEAD',cwd='src').stdout.strip()
open('src/n','w').write('n'); r('git','add','.',cwd='src'); r('git','commit','-qm','b',cwd='src'); B=r('git','rev-parse','HEAD',cwd='src').stdout.strip()
r('git','clone','-q','--bare','src','c.git')
for sig in ('SIGKILL','SIGINT','SIGTERM'):
    shutil.rmtree('k',ignore_errors=True); r('git','worktree','prune',cwd='c.git'); shutil.rmtree('c.git/worktrees',ignore_errors=True)
    p=subprocess.Popen(['git','worktree','add','--quiet','--force','--detach','../k',A],cwd='c.git',env=env,start_new_session=True)
    while not (os.path.isdir('k/big') and os.listdir('k/big')): time.sleep(0.0005)
    os.killpg(p.pid,getattr(signal,sig)); p.wait(); time.sleep(.3)
    print(sig,'k exists',os.path.exists('k'), os.path.exists('c.git/worktrees/k') and os.listdir('c.git/worktrees/k'))
    if os.path.exists('k'):
        print(len(os.listdir('k/big')))
        x=r('git','checkout','--quiet','--detach',A,cwd='k',c=False); print('checkout',x.returncode,x.stderr[:200])
        shutil.rmtree('k'); x=r('git','worktree','add','--quiet','--force','--detach','../k',A,cwd='c.git',c=False); print('add',x.returncode,x.stderr[:200])
