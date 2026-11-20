//! Árvore de agentes e parentesco, derivados a cada rodada (D3, D4).
//!
//! Nada aqui é acumulado: a árvore é função de `(nós vindos do disco, chamadas
//! vistas nos transcripts, atividade, agora)`. Um nó só existe se veio do disco;
//! a [`Chamada`] (evento de criação do sub-agente) apenas o **enriquece**.

use crate::agente::{AgentState, NoAgente, Origem};
use crate::estado::estado;
use crate::ids::{AgentId, ToolUseId};
use chrono::{DateTime, TimeDelta, Utc};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// O que o transcript diz sobre a chamada que criou um sub-agente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chamada {
    /// Transcript em que a chamada apareceu: é o pai por correlação.
    pub origem: Origem,
    pub momento: DateTime<Utc>,
    pub tipo: Option<String>,
    pub descricao: Option<String>,
    pub modelo: Option<String>,
}

/// Pai de um agente: a sessão principal ou outro agente.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Pai {
    Sessao,
    Agente(AgentId),
}

/// Visão derivada de um agente. Não há campo de progresso (D10): o cenário
/// "Progresso não disponível" é garantido pelo tipo, não por convenção.
///
/// Acessar um campo de progresso **não compila** (`E0609`, campo inexistente;
/// o import é válido, então a falha não é de caminho):
///
/// ```compile_fail,E0609
/// use nucleo::VisaoAgente;
///
/// fn quer_progresso(v: &VisaoAgente) -> f64 {
///     v.progresso
/// }
/// ```
///
/// O que a visão expõe é volume de atividade e tempo decorrido (`inicio`):
///
/// ```
/// use nucleo::VisaoAgente;
///
/// fn expoe(v: &VisaoAgente) -> (u64, Option<chrono::DateTime<chrono::Utc>>) {
///     (v.atividade, v.inicio)
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisaoAgente {
    pub id: AgentId,
    pub estado: AgentState,
    pub tipo: Option<String>,
    pub descricao: Option<String>,
    pub modelo: Option<String>,
    /// Derivada da árvore: filho da sessão principal tem profundidade 1.
    pub profundidade: u32,
    pub pai: Pai,
    /// Verdadeiro quando o pai **não pôde ser determinado**: o agente aparece
    /// como filho da sessão principal por falta de coisa melhor, não por fato.
    pub pai_presumido: bool,
    /// Instante da chamada de criação, quando ela foi vista.
    pub inicio: Option<DateTime<Utc>>,
    /// Eventos observados no transcript do agente.
    pub atividade: u64,
}

/// Contagem de agentes por estado. Desconhecido nunca entra em `em_execucao`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Contagem {
    pub em_execucao: usize,
    pub concluidos: usize,
    pub interrompidos: usize,
    pub desconhecidos: usize,
}

impl Contagem {
    pub fn total(&self) -> usize {
        self.em_execucao + self.concluidos + self.interrompidos + self.desconhecidos
    }
}

/// Caminho da sessão principal até um agente em execução.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaminhoVivo {
    pub agente: AgentId,
    /// Ancestrais da raiz até o pai, cada um com o seu estado: os que não estão
    /// em execução são o ancestral encerrado que ainda é caminho.
    pub ancestrais: Vec<(AgentId, AgentState)>,
}

#[derive(Debug, Clone, Default)]
pub struct Arvore {
    agentes: BTreeMap<AgentId, VisaoAgente>,
}

impl Arvore {
    pub fn construir(
        nos: &[NoAgente],
        chamadas: &HashMap<ToolUseId, Chamada>,
        atividade: &HashMap<AgentId, u64>,
        agora: DateTime<Utc>,
        intervalo: TimeDelta,
    ) -> Arvore {
        let conhecidos: HashSet<&AgentId> = nos.iter().map(|n| &n.id).collect();
        let mut agentes = BTreeMap::new();
        for no in nos {
            let meta = no.meta.as_ref();
            let chamada = meta
                .and_then(|m| m.tool_use_id.as_ref())
                .and_then(|t| chamadas.get(t));
            let (pai, pai_presumido) = resolver_pai(no, chamada, &conhecidos);
            agentes.insert(
                no.id.clone(),
                VisaoAgente {
                    id: no.id.clone(),
                    estado: estado(no, agora, intervalo),
                    tipo: meta
                        .and_then(|m| m.tipo.clone())
                        .or_else(|| chamada.and_then(|c| c.tipo.clone())),
                    descricao: meta
                        .and_then(|m| m.descricao.clone())
                        .or_else(|| chamada.and_then(|c| c.descricao.clone())),
                    modelo: meta
                        .and_then(|m| m.modelo.clone())
                        .or_else(|| chamada.and_then(|c| c.modelo.clone())),
                    profundidade: 0,
                    pai,
                    pai_presumido,
                    inicio: chamada.map(|c| c.momento),
                    atividade: atividade.get(&no.id).copied().unwrap_or(0),
                },
            );
        }
        let mut arvore = Arvore { agentes };
        arvore.quebrar_ciclos();
        arvore.calcular_profundidades();
        arvore
    }

    /// Meta malformado pode apontar dois agentes um para o outro. Quem está
    /// num ciclo vira filho presumido da sessão: nada fica sem caminho.
    fn quebrar_ciclos(&mut self) {
        let em_ciclo: Vec<AgentId> = self
            .agentes
            .keys()
            .filter(|id| self.sobe_ate_si(id))
            .cloned()
            .collect();
        for id in em_ciclo {
            if let Some(a) = self.agentes.get_mut(&id) {
                a.pai = Pai::Sessao;
                a.pai_presumido = true;
            }
        }
    }

    fn sobe_ate_si(&self, inicio: &AgentId) -> bool {
        let mut atual = inicio;
        for _ in 0..=self.agentes.len() {
            match self.agentes.get(atual).map(|a| &a.pai) {
                Some(Pai::Agente(pai)) => {
                    if pai == inicio {
                        return true;
                    }
                    atual = pai;
                }
                _ => return false,
            }
        }
        false
    }

    fn calcular_profundidades(&mut self) {
        let profundidades: Vec<(AgentId, u32)> = self
            .agentes
            .keys()
            .map(|id| (id.clone(), self.ancestrais(id).len() as u32 + 1))
            .collect();
        for (id, p) in profundidades {
            if let Some(a) = self.agentes.get_mut(&id) {
                a.profundidade = p;
            }
        }
    }

    /// Ancestrais de `id`, do pai até a raiz (sem a sessão principal).
    fn ancestrais(&self, id: &AgentId) -> Vec<&AgentId> {
        let mut saida = Vec::new();
        let mut atual = id;
        while let Some(VisaoAgente {
            pai: Pai::Agente(pai),
            ..
        }) = self.agentes.get(atual)
        {
            if saida.len() > self.agentes.len() {
                break; // defesa: os ciclos já foram quebrados
            }
            saida.push(pai);
            atual = pai;
        }
        saida
    }

    pub fn len(&self) -> usize {
        self.agentes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.agentes.is_empty()
    }

    pub fn agente(&self, id: &AgentId) -> Option<&VisaoAgente> {
        self.agentes.get(id)
    }

    /// Todos os agentes, em ordem de identificador.
    pub fn agentes(&self) -> impl Iterator<Item = &VisaoAgente> {
        self.agentes.values()
    }

    /// Filhos diretos, por instante de criação e depois por identificador.
    pub fn filhos(&self, pai: &Pai) -> Vec<&VisaoAgente> {
        let mut filhos: Vec<&VisaoAgente> =
            self.agentes.values().filter(|a| &a.pai == pai).collect();
        filhos.sort_by(|a, b| (a.inicio, &a.id).cmp(&(b.inicio, &b.id)));
        filhos
    }

    /// Caminho da sessão principal até o agente (raiz primeiro, o próprio
    /// agente por último). `None` se o agente não existe.
    pub fn caminho_ate(&self, id: &AgentId) -> Option<Vec<&VisaoAgente>> {
        let alvo = self.agentes.get(id)?;
        let mut caminho: Vec<&VisaoAgente> = self
            .ancestrais(id)
            .into_iter()
            .filter_map(|a| self.agentes.get(a))
            .collect();
        caminho.reverse();
        caminho.push(alvo);
        Some(caminho)
    }

    pub fn contagem(&self) -> Contagem {
        let mut c = Contagem::default();
        for a in self.agentes.values() {
            match a.estado {
                AgentState::EmExecucao => c.em_execucao += 1,
                AgentState::Concluido => c.concluidos += 1,
                AgentState::Interrompido => c.interrompidos += 1,
                AgentState::Desconhecido => c.desconhecidos += 1,
            }
        }
        c
    }

    /// Um caminho por agente em execução, em ordem de identificador.
    pub fn caminhos_vivos(&self) -> Vec<CaminhoVivo> {
        self.agentes
            .values()
            .filter(|a| a.estado == AgentState::EmExecucao)
            .map(|a| {
                let mut ancestrais: Vec<(AgentId, AgentState)> = self
                    .ancestrais(&a.id)
                    .into_iter()
                    .filter_map(|id| self.agentes.get(id).map(|v| (id.clone(), v.estado)))
                    .collect();
                ancestrais.reverse();
                CaminhoVivo {
                    agente: a.id.clone(),
                    ancestrais,
                }
            })
            .collect()
    }

    /// Ancestrais **encerrados** (concluído, interrompido ou desconhecido) que
    /// levam a pelo menos um agente em execução: são o caminho. Um ancestral
    /// que não leva a nenhum agente em execução não está neste conjunto.
    pub fn ancestrais_encerrados_no_caminho(&self) -> BTreeSet<AgentId> {
        self.caminhos_vivos()
            .into_iter()
            .flat_map(|c| c.ancestrais)
            .filter(|(_, e)| *e != AgentState::EmExecucao)
            .map(|(id, _)| id)
            .collect()
    }

    pub fn eh_caminho(&self, id: &AgentId) -> bool {
        self.ancestrais_encerrados_no_caminho().contains(id)
    }
}

/// Pai pelo meta; senão, pela correlação com a chamada; senão, presumido.
fn resolver_pai(
    no: &NoAgente,
    chamada: Option<&Chamada>,
    conhecidos: &HashSet<&AgentId>,
) -> (Pai, bool) {
    let existente = |id: &AgentId| id != &no.id && conhecidos.contains(id);
    if let Some(pai) = no
        .meta
        .as_ref()
        .and_then(|m| m.pai.as_ref())
        .filter(|p| existente(p))
    {
        return (Pai::Agente(pai.clone()), false);
    }
    match chamada.map(|c| &c.origem) {
        Some(Origem::Principal) => (Pai::Sessao, false),
        Some(Origem::Subagente(id)) if existente(id) => (Pai::Agente(id.clone()), false),
        _ => (Pai::Sessao, true),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::agente::MetaAgente;
    use chrono::TimeZone;

    const INTERVALO: TimeDelta = TimeDelta::seconds(300);

    fn agora() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, 12, 0, 0)
            .single()
            .expect("data válida")
    }

    fn id(s: &str) -> AgentId {
        AgentId::new(s)
    }

    /// Nó com meta; `concluido: Some(true)` ⇒ concluído, `None` ⇒ vivo/desconhecido
    /// conforme o mtime (`vivo`).
    fn no(
        nome: &str,
        pai: Option<&str>,
        tool: Option<&str>,
        concluido: bool,
        vivo: bool,
    ) -> NoAgente {
        let mtime = Some(agora() - TimeDelta::seconds(if vivo { 5 } else { 9_000 }));
        NoAgente {
            id: id(nome),
            meta: Some(MetaAgente {
                tipo: Some("geral".into()),
                descricao: None,
                tool_use_id: tool.map(ToolUseId::new),
                profundidade: None,
                pai: pai.map(AgentId::new),
                modelo: None,
                concluido: concluido.then_some(true),
                interrompido_pelo_usuario: None,
            }),
            mtime_meta: mtime,
            mtime_transcript: mtime,
        }
    }

    fn chamada(origem: Origem) -> Chamada {
        Chamada {
            origem,
            momento: agora(),
            tipo: None,
            descricao: None,
            modelo: None,
        }
    }

    fn construir(nos: &[NoAgente], chamadas: &HashMap<ToolUseId, Chamada>) -> Arvore {
        Arvore::construir(nos, chamadas, &HashMap::new(), agora(), INTERVALO)
    }

    /// avô(1) -> pai(2) -> neto(4); 3 é irmão de 2.
    fn tres_niveis(estados: [(bool, bool); 4]) -> Vec<NoAgente> {
        let [(c1, v1), (c2, v2), (c3, v3), (c4, v4)] = estados;
        vec![
            no("1", None, Some("t1"), c1, v1),
            no("2", Some("1"), Some("t2"), c2, v2),
            no("3", Some("1"), Some("t3"), c3, v3),
            no("4", Some("2"), Some("t4"), c4, v4),
        ]
    }

    fn chamadas_principal() -> HashMap<ToolUseId, Chamada> {
        HashMap::from([(ToolUseId::new("t1"), chamada(Origem::Principal))])
    }

    /// Cenário "Progresso não disponível": a visão expõe volume de atividade e
    /// início (tempo decorrido = agora - início) e nenhuma fração de conclusão.
    /// A desestruturação é **exaustiva** (sem `..`): um campo novo, de progresso
    /// ou qualquer outro, quebra a compilação aqui e obriga a decidir de novo.
    #[test]
    fn visao_expoe_atividade_e_tempo_decorrido_e_nenhum_progresso() {
        let nos = vec![no("1", None, Some("t1"), false, true)];
        let mut chamadas = chamadas_principal();
        chamadas.insert(
            ToolUseId::new("t1"),
            Chamada {
                momento: agora() - TimeDelta::seconds(42),
                ..chamada(Origem::Principal)
            },
        );
        let atividade = HashMap::from([(id("1"), 7u64)]);
        let arv = Arvore::construir(&nos, &chamadas, &atividade, agora(), INTERVALO);
        let VisaoAgente {
            id: _,
            estado: _,
            tipo: _,
            descricao: _,
            modelo: _,
            profundidade: _,
            pai: _,
            pai_presumido: _,
            inicio,
            atividade,
        } = arv.agente(&id("1")).expect("existe").clone();
        assert_eq!(atividade, 7, "volume de atividade");
        assert_eq!(
            agora() - inicio.expect("início visto"),
            TimeDelta::seconds(42),
            "tempo decorrido"
        );
    }

    #[test]
    fn parentesco_tres_niveis_e_caminho_da_sessao() {
        let nos = tres_niveis([(true, false); 4]);
        let arv = construir(&nos, &chamadas_principal());
        let ids = |v: Vec<&VisaoAgente>| {
            v.into_iter()
                .map(|a| a.id.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(arv.filhos(&Pai::Sessao)), ["1"]);
        assert_eq!(ids(arv.filhos(&Pai::Agente(id("1")))), ["2", "3"]);
        assert_eq!(ids(arv.filhos(&Pai::Agente(id("2")))), ["4"]);
        assert!(arv.filhos(&Pai::Agente(id("4"))).is_empty());
        let prof = |s: &str| arv.agente(&id(s)).map(|a| a.profundidade);
        assert_eq!(
            [prof("1"), prof("2"), prof("3"), prof("4")],
            [Some(1), Some(2), Some(2), Some(3)]
        );
        assert_eq!(
            ids(arv.caminho_ate(&id("4")).expect("existe")),
            ["1", "2", "4"]
        );
        assert_eq!(
            arv.agente(&id("4")).map(|a| &a.pai),
            Some(&Pai::Agente(id("2")))
        );
    }

    #[test]
    fn parentesco_cai_na_correlacao_quando_o_meta_nao_traz_pai() {
        let nos = vec![
            no("1", None, Some("t1"), true, false),
            no("2", None, Some("t2"), true, false),
        ];
        let mut chamadas = chamadas_principal();
        chamadas.insert(ToolUseId::new("t2"), chamada(Origem::Subagente(id("1"))));
        let arv = construir(&nos, &chamadas);
        let a2 = arv.agente(&id("2")).expect("existe");
        assert_eq!((&a2.pai, a2.pai_presumido), (&Pai::Agente(id("1")), false));
        let a1 = arv.agente(&id("1")).expect("existe");
        assert_eq!((&a1.pai, a1.pai_presumido), (&Pai::Sessao, false));
    }

    #[test]
    fn parentesco_pai_presumido_e_sinalizado() {
        // Sem toolUseId (nada a correlacionar), sem pai no meta, pai fantasma e ciclo.
        let nos = vec![
            no("sem_tool", None, None, true, false),
            no("fantasma", Some("nao_existe"), None, true, false),
            no("c1", Some("c2"), None, true, false),
            no("c2", Some("c1"), None, true, false),
            no("proprio", Some("proprio"), None, true, false),
        ];
        let arv = construir(&nos, &HashMap::new());
        for a in arv.agentes() {
            assert_eq!(a.pai, Pai::Sessao, "{}", a.id.as_str());
            assert!(a.pai_presumido, "{}", a.id.as_str());
            assert_eq!(a.profundidade, 1);
        }
    }

    #[test]
    fn parentesco_chamada_de_origem_desconhecida_e_presumido() {
        let nos = vec![no("1", None, Some("t1"), true, false)];
        let chamadas = HashMap::from([(
            ToolUseId::new("t1"),
            chamada(Origem::Subagente(id("sumiu"))),
        )]);
        let a = construir(&nos, &chamadas);
        assert!(a.agente(&id("1")).is_some_and(|a| a.pai_presumido));
    }

    #[test]
    fn caminho_vivo_tabela() {
        use AgentState::*;
        // (nome, estados dos 4 nós (concluido, vivo), ancestrais encerrados esperados, é caminho de 1/2/3)
        type Caso = (&'static str, [(bool, bool); 4], Vec<&'static str>);
        let casos: Vec<Caso> = vec![
            // avô concluído, pai desconhecido (sem finished, frio), neto em execução
            (
                "avô concluído, pai desconhecido, neto vivo",
                [(true, false), (false, false), (true, false), (false, true)],
                vec!["1", "2"],
            ),
            ("todos vivos: nenhum encerrado", [(false, true); 4], vec![]),
            (
                "neto concluído: ninguém é caminho",
                [(true, false); 4],
                vec![],
            ),
            (
                "só o irmão vivo: só o avô é caminho",
                [(true, false), (true, false), (false, true), (true, false)],
                vec!["1"],
            ),
            (
                "pai vivo: o avô é caminho até ele, o neto concluído não",
                [(true, false), (false, true), (true, false), (true, false)],
                vec!["1"],
            ),
        ];
        for (nome, estados, esperado) in casos {
            let arv = construir(&tres_niveis(estados), &chamadas_principal());
            let encontrado: Vec<String> = arv
                .ancestrais_encerrados_no_caminho()
                .into_iter()
                .map(|a| a.as_str().to_owned())
                .collect();
            assert_eq!(encontrado, esperado, "{nome}");
            for a in arv.agentes() {
                assert_eq!(
                    arv.eh_caminho(&a.id),
                    esperado.contains(&a.id.as_str()),
                    "{nome}: {}",
                    a.id.as_str()
                );
                if a.estado == EmExecucao {
                    assert!(
                        !arv.eh_caminho(&a.id),
                        "em execução não é 'encerrado no caminho'"
                    );
                }
            }
        }
        // Distingue encerrado de em execução dentro do caminho.
        let arv = construir(
            &tres_niveis([(true, false), (false, true), (true, false), (false, true)]),
            &chamadas_principal(),
        );
        let caminhos = arv.caminhos_vivos();
        let do_neto = caminhos
            .iter()
            .find(|c| c.agente == id("4"))
            .expect("neto vivo");
        assert_eq!(
            do_neto.ancestrais,
            vec![(id("1"), Concluido), (id("2"), EmExecucao)]
        );
    }

    #[test]
    fn contagem_por_estado_soma_o_total_e_desconhecido_nao_e_em_execucao() {
        let mut nos = tres_niveis([(true, false), (false, true), (false, false), (false, false)]);
        if let Some(m) = nos[3].meta.as_mut() {
            m.interrompido_pelo_usuario = Some(true);
        }
        let c = construir(&nos, &chamadas_principal()).contagem();
        assert_eq!(
            c,
            Contagem {
                em_execucao: 1,
                concluidos: 1,
                interrompidos: 1,
                desconhecidos: 1
            }
        );
        assert_eq!(c.total(), nos.len());
    }

    #[test]
    fn chamada_so_enriquece_nunca_cria_no() {
        let nos = vec![no("1", None, Some("t1"), true, false)];
        let mut chamadas = chamadas_principal();
        chamadas.insert(ToolUseId::new("fantasma"), chamada(Origem::Principal));
        assert_eq!(construir(&nos, &chamadas).len(), 1);
        assert_eq!(construir(&nos, &HashMap::new()).len(), 1);
    }
}
