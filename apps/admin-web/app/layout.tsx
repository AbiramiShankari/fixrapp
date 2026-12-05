import './globals.css'; import type {Metadata} from 'next';
export const metadata:Metadata={title:'Fixr Admin',description:'Field service operations, beautifully coordinated.'};
export default function Layout({children}:{children:React.ReactNode}){return <html lang="en"><body>{children}</body></html>}
