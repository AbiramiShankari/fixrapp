import './globals.css'; import type {Metadata} from 'next';
export const metadata:Metadata={title:'ID FIXR Operations',description:'Field service operations, beautifully coordinated.'};
export default function Layout({children}:{children:React.ReactNode}){return <html lang="en"><body>{children}</body></html>}
