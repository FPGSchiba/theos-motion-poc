# Random-weight MLPs (300 in, 40 out, ReLU) as ONNX plus flat f32 files for the hand-written version.
import numpy as np, onnx
from onnx import helper as h, numpy_helper as nh, TensorProto as T
rng=np.random.default_rng(1)
for name,hid in {'s2x128':[128,128],'m3x512':[512]*3,'l1024':[1024,1024,512]}.items():
    d=[300]+hid+[40];n=[];init=[];raw=[];x='x'
    for i,(a,b) in enumerate(zip(d,d[1:])):
        W=(rng.standard_normal((a,b))/np.sqrt(a)*1.4).astype('f4');B=(rng.standard_normal(b)*.01).astype('f4')
        raw+=[W.ravel(),B];init+=[nh.from_array(W,'W%d'%i),nh.from_array(B,'B%d'%i)]
        last=i==len(d)-2;o='y' if last else 'h%d'%i
        n.append(h.make_node('Gemm',[x,'W%d'%i,'B%d'%i],[o]))
        if not last: n.append(h.make_node('Relu',[o],['r%d'%i]));x='r%d'%i
    g=h.make_graph(n,name,[h.make_tensor_value_info('x',T.FLOAT,['n',300])],[h.make_tensor_value_info('y',T.FLOAT,['n',40])],init)
    m=h.make_model(g,opset_imports=[h.make_opsetid('',17)]);m.ir_version=9
    onnx.save(m,'models/%s.onnx'%name);np.concatenate(raw).tofile('models/%s.f32'%name)
    print(name,d,'params',sum(r.size for r in raw))
