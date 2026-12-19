import { resolve } from 'node:path'
export default {
  clearScreen:false,
  server:{port:5173,strictPort:true},
  build:{outDir:'dist',rollupOptions:{input:{main:resolve(__dirname,'index.html'),panel:resolve(__dirname,'panel.html')}}}
}
