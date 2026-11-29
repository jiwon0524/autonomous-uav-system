import socket, subprocess, tempfile, os, secrets
with tempfile.TemporaryDirectory(prefix='fs-canary-') as d:
 p=d+'/sock'; n='firescene-'+secrets.token_hex(16)
 with socket.socket(socket.AF_UNIX) as a, socket.socket(socket.AF_UNIX) as b, socket.socket(socket.AF_INET) as c:
  a.bind(p);a.listen();b.bind('\0'+n);b.listen();c.bind(('127.0.0.1',0));c.listen()
  for family, addr in [(socket.AF_UNIX,p),(socket.AF_UNIX,'\0'+n),(socket.AF_INET,c.getsockname())]:
   with socket.socket(family) as s: s.connect(addr)
  code='''import os,socket,sys,errno,tempfile\np,n,port=sys.argv[1:]\nfor family,address in [(socket.AF_UNIX,p),(socket.AF_UNIX,"\\0"+n),(socket.AF_INET,("127.0.0.1",int(port)))]:\n s=socket.socket(family);s.settimeout(2)\n try:s.connect(address)\n except OSError as e:\n  assert e.errno in (errno.ENOENT,errno.EACCES,errno.EPERM,errno.ECONNREFUSED,errno.ENETUNREACH,errno.EHOSTUNREACH),e\n else:raise RuntimeError("host canary reachable")\n finally:s.close()\na,b=socket.socketpair();a.sendall(b"x");assert b.recv(1)==b"x"\na=socket.socket(socket.AF_INET,socket.SOCK_DGRAM);a.bind(("127.0.0.1",0));a.settimeout(2);b=socket.socket(socket.AF_INET,socket.SOCK_DGRAM);b.sendto(b"x",a.getsockname());assert a.recv(1)==b"x"\nassert os.access("/dev/shm",os.W_OK)\nassert not os.path.exists("/home/jiwon")\ntry:os.mknod("/tmp/device",0o20600,os.makedev(1,3))\nexcept PermissionError:pass\nelse:raise RuntimeError("mknod allowed")\nprint("PASS: host canaries denied, local unix and udp, private shm writable, mknod denied")'''
  subprocess.run(['podman','exec','firescene-sitl-eval','python3','-c',code,p,n,str(c.getsockname()[1])],check=True)
